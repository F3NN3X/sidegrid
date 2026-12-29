//! `/api/backups`: making one, putting one back, giving one away as a file and taking one in.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use super::limits::{Lasts, STALL};
use crate::store::{Backup, Counts, InBackup, Made, Restored, Store, TOLD, Why};
use axum::body::{Body, Bytes, HttpBody};
use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::IntoResponse;
use futures_util::stream;
use serde_json::Value;
use sidegrid_formats::types::{
    WireBackup, WireBackupCounts, WireBackupFile, WireBackupFileWhy, WireBackupPackage,
    WireBackups, WireRestored,
};
use std::fs::File;
use std::future::poll_fn;
use std::io::{self, Read};
use std::num::NonZeroU64;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio::time::timeout;

type App = State<Arc<Shared>>;

/// So much of a file is read at once, and so many of those wait.
const PIECE: usize = 256 * 1024;
const PIECES: usize = 4;

fn told(Made { name, left, .. }: Made) -> WireBackup {
    WireBackup { name, left }
}

fn counts(counts: &Counts) -> WireBackupCounts {
    WireBackupCounts {
        screens: counts.screens,
        widgets: counts.widgets,
        pieces: Some(counts.pieces),
        themes: counts.themes,
        changes: counts.changes,
        files: counts.files,
        displays: counts.displays,
        connections: counts.connections,
        alerts: counts.alerts,
        scenes: counts.scenes,
        settings: counts.settings,
        others: counts.others.then_some(true),
    }
}

fn listed(backup: Backup) -> WireBackupFile {
    let mut told = WireBackupFile {
        name: backup.name,
        bytes: backup.bytes,
        made: backup.made,
        why: match backup.why {
            Why::You => WireBackupFileWhy::You,
            Why::Update => WireBackupFileWhy::Update,
            Why::Restore => WireBackupFileWhy::Restore,
            Why::Reset => WireBackupFileWhy::Reset,
            Why::Schedule => WireBackupFileWhy::Schedule,
            Why::File => WireBackupFileWhy::File,
            Why::Unknown => WireBackupFileWhy::Unknown,
        },
        program: None,
        inside: None,
        packages: Vec::new(),
        left: Vec::new(),
        more: None,
        problem: None,
    };
    let InBackup {
        counts: has,
        made,
        program,
        packages,
        left,
    } = match backup.inside {
        Ok(inside) => inside,
        Err(problem) => {
            told.problem = Some(problem);
            return told;
        }
    };
    told.inside = Some(counts(&has));
    told.made = made.unwrap_or(told.made);
    told.program = (!program.is_empty()).then_some(program);
    let package = |own: crate::store::Package| WireBackupPackage {
        id: own.id,
        title: own.title,
        here: own.is_here,
    };
    told.packages = packages.into_iter().map(package).collect();
    told.more = NonZeroU64::new(left.len().saturating_sub(TOLD) as u64);
    told.left = left.into_iter().take(TOLD).collect();
    told
}

pub async fn all(State(shared): App) -> Answer {
    let (backups, now) = shared.files(|store| store.backups()).await?;
    let told = WireBackups {
        backups: backups.into_iter().map(listed).collect(),
        now: now.as_ref().map(counts),
    };
    Ok(json(StatusCode::OK, &told))
}

/// `{ "update": true }` is the app's, before it has itself replaced by another version.
pub async fn make(State(shared): App, body: Bytes) -> Answer {
    let said: Option<Value> = serde_json::from_slice(&body).ok();
    let is_update = said.is_some_and(|s| s.get("update") == Some(&Value::Bool(true)));
    let make = move |store: &Store| {
        if is_update {
            store.back_up_before_update()
        } else {
            store.back_up()
        }
    };
    let made = shared.files(make).await?;
    Ok(json(StatusCode::CREATED, &told(made)))
}

/// Puts one back. When it doesn't have everything it says so first, and `{ "accept": true }` goes on.
pub async fn restore(State(shared): App, Path(name): Path<String>, body: Bytes) -> Answer {
    let said: Option<Value> = serde_json::from_slice(&body).ok();
    let accept = said.is_some_and(|s| s.get("accept") == Some(&Value::Bool(true)));
    let done = Arc::clone(&shared).files(move |store| store.restore(&name, accept));
    let Restored {
        before,
        backup,
        packages,
        sent,
    } = done.await?;
    let own = Arc::clone(&shared.packages);
    let _ = tokio::task::spawn_blocking(move || own.expect(&packages, &sent)).await;
    shared.tell().await?;
    Ok(json(StatusCode::OK, &WireRestored { before, backup }))
}

pub async fn delete(State(shared): App, Path(name): Path<String>) -> Answer {
    shared
        .files(move |store| store.delete_backup(&name))
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// Reads a file to its end, as fast as somebody takes it.
fn send(mut file: File, to: &mpsc::Sender<io::Result<Bytes>>) {
    loop {
        let mut piece = vec![0; PIECE];
        let read = file.read(&mut piece).map(|read| {
            piece.truncate(read);
            Bytes::from(piece)
        });
        let is_last = read.as_ref().map_or(true, Bytes::is_empty);
        let is_empty = read.as_ref().is_ok_and(Bytes::is_empty);
        if is_empty || to.blocking_send(read).is_err() || is_last {
            return;
        }
    }
}

/// The file itself, to be kept somewhere else.
pub async fn one(State(shared): App, Path(name): Path<String>) -> Answer {
    let as_file = format!("attachment; filename=\"{name}.zip\"");
    let (file, bytes) = shared.files(move |store| store.backup_file(&name)).await?;
    let (to, from) = mpsc::channel(PIECES);
    tokio::task::spawn_blocking(move || send(file, &to));
    let pieces = stream::unfold(from, |mut from| async {
        let piece = from.recv().await?;
        Some((piece, from))
    });
    let headers = [
        (header::CONTENT_TYPE, "application/zip".to_string()),
        (header::CONTENT_LENGTH, bytes.to_string()),
        (header::CONTENT_DISPOSITION, as_file),
    ];
    let mut answer = (headers, Body::from_stream(pieces)).into_response();
    answer.extensions_mut().insert(Lasts);
    Ok(answer)
}

/// What comes in, for who reads it on another thread. One that breaks off is an error, and never a shorter file.
struct Incoming {
    from: mpsc::Receiver<io::Result<Bytes>>,
    piece: Bytes,
}

impl Read for Incoming {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        while self.piece.is_empty() {
            match self.from.blocking_recv() {
                // An empty one says that it was all.
                Some(Ok(piece)) if piece.is_empty() => return Ok(0),
                Some(piece) => self.piece = piece?,
                None => return Err(io::ErrorKind::UnexpectedEof.into()),
            }
        }
        let length = to.len().min(self.piece.len());
        to[..length].copy_from_slice(&self.piece.split_to(length));
        Ok(length)
    }
}

/// Whether all of it came, as far as anybody wanted it.
async fn receive(mut body: Body, to: mpsc::Sender<io::Result<Bytes>>) -> bool {
    loop {
        let next = poll_fn(|cx| Pin::new(&mut body).poll_frame(cx));
        let piece = match timeout(STALL, next).await {
            Ok(None) => {
                let _ = to.send(Ok(Bytes::new())).await;
                return true;
            }
            Ok(Some(Ok(frame))) => frame.into_data().unwrap_or_default(),
            Ok(Some(Err(_))) | Err(_) => return false,
        };
        // Nobody reads any more: it was refused.
        if !piece.is_empty() && to.send(Ok(piece)).await.is_err() {
            return true;
        }
    }
}

/// Takes in the backup that is the body. It is only with the others then, and not put back.
pub async fn take_in(State(shared): App, body: Body) -> Answer {
    let (to, from) = mpsc::channel(PIECES);
    let incoming = Incoming {
        from,
        piece: Bytes::new(),
    };
    let take = shared.files(move |store| store.take_in_backup(incoming));
    let (name, is_whole) = tokio::join!(take, receive(body, to));
    if !is_whole {
        let say = "Incomplete upload. Send the file again.";
        return Err(Wrong::new(StatusCode::BAD_REQUEST, "broken-off", say));
    }
    let name = name?;
    let left = Vec::new();
    Ok(json(StatusCode::CREATED, &WireBackup { name, left }))
}
