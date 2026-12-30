//! The WinRT side: the system's media session manager, read on one thread of its own, because a call there waits for the system.
//! Every wait has a limit, so a player that never answers costs one read and not the thread. Nothing is written to the session
//! but the four acts of the source.

use crate::media::beside::{Did, Hears, for_program, is_spotify};
use crate::media::cover::{self, Change};
use crate::media::tint;
use crate::media::{Act, Link, Machine, Track};
use crate::reading::Stop;
use crate::wake;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};
use tokio::sync::watch;
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Imaging::{
    BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat, BitmapTransform, ColorManagementMode,
    ExifOrientationMode,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionMediaProperties as Properties,
};
use windows::Storage::Streams::{DataReader, DataWriter, IInputStream, InMemoryRandomAccessStream};
use windows::Win32::System::Com::CoIncrementMTAUsage;
use windows::core::{Interface, RuntimeType};
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

/// How long a burst of events (a track change fires several) settles before the session is read.
const SETTLE: Duration = Duration::from_millis(150);
/// How often the loop looks at whether it is to stop, and at what is due without an event: a cover read again.
const IDLE: Duration = Duration::from_secs(1);
/// What waited longer than this is not done any more.
const STALE: Duration = Duration::from_secs(2);
/// How long a player has to say whether it did something. With `STALE` it is less than whoever asked waits.
const ACT_LIMIT: Duration = Duration::from_millis(1500);
/// How long what was read last of a player stays, when that can't be read any more.
const HOLDS: Duration = Duration::from_secs(10);
/// The longest one call to the system is waited for.
const CALL_LIMIT: Duration = Duration::from_secs(3);
/// The biggest cover read from the system.
const COVER_LARGEST: u64 = 4 * 1024 * 1024;
/// 100 ns ticks from 1601 (a WinRT DateTime) to 1970.
const EPOCH_TICKS: i64 = 116_444_736_000_000_000;

#[derive(Default)]
pub struct System;

enum Wake {
    Changed,
    Act(Act, Instant, Option<Hears>),
}

/// Stops the thread when the link goes.
struct Guard {
    stop: Arc<AtomicBool>,
    wake: Sender<Wake>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = self.wake.send(Wake::Changed);
    }
}

impl Machine for System {
    fn open(&self) -> Result<Link, Stop> {
        let (tracks, seen) = watch::channel(None);
        let busy = super::Busy::new();
        let (wake, events) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (wake, stop, thread_busy) = (wake.clone(), stop.clone(), busy.clone());
            std::thread::Builder::new()
                .name("media-session".into())
                .spawn(move || run(&tracks, &events, &wake, &stop, &thread_busy))
        };
        thread.map_err(|e| Stop::new("thread", e.to_string()))?;
        let send = {
            let wake = wake.clone();
            Box::new(move |act, hears| {
                let _ = wake.send(Wake::Act(act, Instant::now(), hears));
            })
        };
        Ok(Link {
            tracks: seen,
            send,
            hung: Box::new(move || busy.hung(super::HUNG)),
            guard: Box::new(Guard { stop, wake }),
        })
    }
}

/// The handlers on the session being followed, taken off when it goes, and when one of them fails to be put on.
struct Followed {
    session: Session,
    id: String,
    tokens: Vec<i64>,
}

impl Followed {
    fn new(session: Session, id: String, wake: &Sender<Wake>) -> windows::core::Result<Self> {
        let mut followed = Self {
            session,
            id,
            tokens: Vec::new(),
        };
        let first = followed.session.MediaPropertiesChanged(&waker(wake))?;
        followed.tokens.push(first);
        let second = followed.session.PlaybackInfoChanged(&waker(wake))?;
        followed.tokens.push(second);
        let third = followed.session.TimelinePropertiesChanged(&waker(wake))?;
        followed.tokens.push(third);
        Ok(followed)
    }
}

impl Drop for Followed {
    fn drop(&mut self) {
        for (n, token) in self.tokens.iter().enumerate() {
            let _ = match n {
                0 => self.session.RemoveMediaPropertiesChanged(*token),
                1 => self.session.RemovePlaybackInfoChanged(*token),
                _ => self.session.RemoveTimelinePropertiesChanged(*token),
            };
        }
    }
}

/// A handler that only wakes the loop: the event says something changed, the loop reads what.
fn waker<S: RuntimeType + 'static, A: RuntimeType + 'static>(
    wake: &Sender<Wake>,
) -> TypedEventHandler<S, A> {
    let wake = wake.clone();
    TypedEventHandler::new(move |_, _| {
        let _ = wake.send(Wake::Changed);
        Ok(())
    })
}

/// The result of `op`, or None when it fails or is not done in `limit` (it is then cancelled). While it waits, `busy` is told every
/// second that the thread is alive, so a wait that is longer than what a call may last is not taken for a call that hangs.
pub(super) fn wait<T: RuntimeType + 'static>(
    op: windows::core::Result<IAsyncOperation<T>>,
    limit: Duration,
    busy: Option<&super::Busy>,
) -> Option<T> {
    let op = op.ok()?;
    let (done, finished) = channel::<()>();
    op.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
        let _ = done.send(());
        Ok(())
    }))
    .ok()?;
    let end = std::time::Instant::now() + limit;
    loop {
        if let Some(busy) = busy {
            busy.begin();
        }
        let left = end.saturating_duration_since(std::time::Instant::now());
        match finished.recv_timeout(left.min(Duration::from_secs(1))) {
            Ok(()) => break,
            Err(_) if left > Duration::from_secs(1) => {}
            Err(_) => {
                let _ = op.Cancel();
                return None;
            }
        }
    }
    op.GetResults().ok()
}

fn text(value: windows::core::Result<windows::core::HSTRING>) -> String {
    value.map(|h| h.to_string_lossy()).unwrap_or_default()
}

/// A player's name from its AppUserModelId: what Windows calls it in its list of apps, which is the only name of one whose id is a
/// code. Else the part after `!` of a packaged app's, else the id without `.exe`.
fn app_name(id: &str) -> String {
    if let Some(name) = super::names::listed(id) {
        return name;
    }
    let id = id.rsplit_once('!').map_or(id, |(_, name)| name);
    let id = id
        .strip_suffix(".exe")
        .or_else(|| id.strip_suffix(".EXE"))
        .unwrap_or(id);
    id.trim().to_string()
}

fn read_cover(props: &Properties, busy: &super::Busy) -> Option<Vec<u8>> {
    let stream = wait(
        props.Thumbnail().ok()?.OpenReadAsync(),
        CALL_LIMIT,
        Some(busy),
    )?;
    let size = stream.Size().ok()?;
    if size == 0 || size > COVER_LARGEST {
        return None;
    }
    let input: IInputStream = stream.cast().ok()?;
    let reader = DataReader::CreateDataReader(&input).ok()?;
    let loaded = wait(reader.LoadAsync(size as u32), CALL_LIMIT, Some(busy))? as usize;
    let mut bytes = vec![0u8; loaded];
    reader.ReadBytes(&mut bytes).ok()?;
    Some(bytes)
}

/// How many pixels each side of the picture has that a colour is looked for in.
const SMALL: u32 = 48;

/// A picture made small, as red, green, blue and how solid each pixel is. Windows takes it apart. None for one that it can't read.
fn small(bytes: &[u8], busy: &super::Busy) -> Option<Vec<u8>> {
    let stream = InMemoryRandomAccessStream::new().ok()?;
    let writer = DataWriter::CreateDataWriter(&stream.GetOutputStreamAt(0).ok()?).ok()?;
    writer.WriteBytes(bytes).ok()?;
    wait(writer.StoreAsync(), CALL_LIMIT, Some(busy))?;
    let decoder = wait(BitmapDecoder::CreateAsync(&stream), CALL_LIMIT, Some(busy))?;
    let transform = BitmapTransform::new().ok()?;
    transform.SetScaledWidth(SMALL).ok()?;
    transform.SetScaledHeight(SMALL).ok()?;
    let read = decoder.GetPixelDataTransformedAsync(
        BitmapPixelFormat::Rgba8,
        BitmapAlphaMode::Straight,
        &transform,
        ExifOrientationMode::IgnoreExifOrientation,
        ColorManagementMode::DoNotColorManage,
    );
    let pixels = wait(read, CALL_LIMIT, Some(busy))?.DetachPixelData().ok()?;
    Some(pixels.to_vec())
}

/// Apple Music puts the album behind the artist and leaves the field for it empty. Another player's artist can really have a dash in the
/// name, so only what Apple Music says is parted, and only where it can be parted in one way.
fn parted(id: &str, artist: String, album: String) -> (String, String) {
    if !id.starts_with("AppleInc.AppleMusicWin_") || !album.is_empty() {
        return (artist, album);
    }
    let mut parts = artist.split(" — ");
    match (parts.next(), parts.next(), parts.next()) {
        (Some(by), Some(on), None) if !by.trim().is_empty() && !on.trim().is_empty() => {
            (by.trim().into(), on.trim().into())
        }
        _ => (artist, album),
    }
}

/// The system's media controls can stop telling of a player, and then say for good that there is none. Asked for again they know it, so
/// they are after a while with nothing to read, later each time, and at once when the PC woke up.
struct Renewal {
    /// Since when there is nothing, and how long it may stay so.
    empty: Option<Instant>,
    wait: Duration,
    wakes: u64,
    /// They were to be asked for again, and didn't come. What the old ones say is no proof then.
    is_owed: bool,
}

impl Renewal {
    const FIRST: Duration = Duration::from_secs(30);
    const LONGEST: Duration = Duration::from_secs(120);

    fn new(wakes: u64) -> Self {
        Self {
            empty: None,
            wait: Self::FIRST,
            wakes,
            is_owed: false,
        }
    }

    /// The new ones are there.
    fn came(&mut self) {
        self.is_owed = false;
    }

    /// How the last read went.
    fn read(&mut self, is_there: bool, now: Instant) {
        if is_there && !self.is_owed {
            (self.empty, self.wait) = (None, Self::FIRST);
        } else {
            self.empty.get_or_insert(now);
        }
    }

    /// Whether they are to be asked for again now. When that fails, they are again after the next wait.
    fn is_due(&mut self, now: Instant, wakes: u64) -> bool {
        if std::mem::replace(&mut self.wakes, wakes) != wakes {
            (self.empty, self.wait, self.is_owed) = (Some(now), Self::FIRST, true);
            return true;
        }
        let is_due = self.empty.is_some_and(|since| now - since >= self.wait);
        if is_due {
            (self.empty, self.is_owed) = (Some(now), true);
            self.wait = (self.wait * 2).min(Self::LONGEST);
        }
        is_due
    }
}

/// Whose track is shown, and since when that player can't be read.
#[derive(Default)]
struct Held {
    of: Option<String>,
    since: Option<Instant>,
}

impl Held {
    /// How the last read of the player with this id went. Whether what is shown may stay.
    fn read(&mut self, id: Option<&str>, is_read: bool, now: Instant) -> bool {
        if is_read {
            (self.of, self.since) = (id.map(Into::into), None);
            return true;
        }
        let is_same = id.is_some() && self.is_of(id);
        let stays = is_same && now - *self.since.get_or_insert(now) < HOLDS;
        if !stays {
            *self = Self::default();
        }
        stays
    }

    /// Whether what is shown is of this player.
    fn is_of(&self, id: Option<&str>) -> bool {
        self.of.as_deref() == id
    }
}

/// What the thread keeps between reads of the cover.
#[derive(Default)]
struct Covers {
    track: cover::Track,
    held: Option<Arc<Vec<u8>>>,
    /// Its colour, worked out once.
    tint: Option<String>,
    id: u64,
}

/// The session as it is now; None when the system could not say.
fn read(session: &Session, id: &str, covers: &mut Covers, busy: &super::Busy) -> Option<Track> {
    let props = wait(session.TryGetMediaPropertiesAsync(), CALL_LIMIT, Some(busy))?;
    let (title, artist, album) = (
        text(props.Title()),
        text(props.Artist()),
        text(props.AlbumTitle()),
    );
    let (artist, album) = parted(id, artist, album);
    let info = session.GetPlaybackInfo().ok();
    let status = info.as_ref().and_then(|i| i.PlaybackStatus().ok());
    let playing = status.is_some_and(|s| s.0 == 4);
    // Some players leave it out, and some say 0 while they play.
    let rate = info.and_then(|i| i.PlaybackRate().ok()?.Value().ok());
    let rate = rate.filter(|rate| rate.is_finite() && *rate > 0.0);
    let timeline = session.GetTimelineProperties().ok();
    let start = timeline
        .as_ref()
        .and_then(|t| t.StartTime().ok())
        .map_or(0, |t| t.duration / 10_000);
    let length = timeline
        .as_ref()
        .and_then(|t| t.EndTime().ok())
        .map(|t| t.duration / 10_000 - start)
        .filter(|d| *d > 0);
    // A player that never stamps its timeline has no position to go on from: unknown.
    let position = timeline.as_ref().and_then(|t| {
        let reported = t.Position().ok()?.duration / 10_000 - start;
        let updated = (t.LastUpdatedTime().ok()?.universal_time - EPOCH_TICKS) / 10_000;
        let now = unix_ms();
        let moved = if playing {
            ((now - updated).max(0) as f64 * rate.unwrap_or(1.0)) as i64
        } else {
            0
        };
        (updated > 0).then(|| {
            let at = (reported + moved).max(0);
            length.map_or(at, |top| at.min(top))
        })
    });
    let album_of = if album.is_empty() {
        String::new()
    } else {
        let by = text(props.AlbumArtist());
        format!(
            "{id}\n{}\n{album}",
            if by.is_empty() { &artist } else { &by }
        )
    };
    let key = format!("{id}\n{title}\n{artist}\n{album}");
    let held = covers.held.as_ref().map(|b| cover::hash(b));
    match covers
        .track
        .step(&key, &album_of, held, || read_cover(&props, busy))
    {
        Change::Keep => {}
        Change::Set(bytes) => {
            covers.id += 1;
            let pixels = small(&bytes, busy);
            covers.tint = pixels.and_then(|pixels| tint::of(&pixels));
            covers.held = Some(Arc::new(bytes));
        }
        Change::Clear => {
            covers.id += 1;
            covers.held = None;
            covers.tint = None;
        }
    }
    Some(Track {
        key,
        title,
        artist,
        album,
        app: app_name(id),
        in_spotify: is_spotify(id),
        playing,
        rate,
        length: length.map(|ms| ms as f64 / 1000.0),
        position: position.map(|ms| ms as f64 / 1000.0),
        cover: (
            if covers.held.is_some() { covers.id } else { 0 },
            covers.held.clone(),
        ),
        tint: covers.tint.clone(),
    })
}

fn unix_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Does what a person asked, on the session that is followed, and says what the player made of it.
fn act(session: &Session, act: Act, busy: &super::Busy) -> Did {
    let wanted = match act {
        Act::Play => Some(true),
        Act::Pause => Some(false),
        _ => None,
    };
    let asked = match act {
        Act::PlayPause => session.TryTogglePlayPauseAsync(),
        Act::Play => session.TryPlayAsync(),
        Act::Pause => session.TryPauseAsync(),
        Act::Next => session.TrySkipNextAsync(),
        Act::Back => session.TrySkipPreviousAsync(),
        Act::Seek(seconds) => {
            let start = session
                .GetTimelineProperties()
                .and_then(|t| t.StartTime())
                .map_or(0, |t| t.duration);
            session.TryChangePlaybackPositionAsync(start.saturating_add((seconds * 1e7) as i64))
        }
        // Nobody asked whose session it is.
        Act::InSpotify(..) => return Did::Not,
    };
    let did = match asked {
        Err(_) => Some(false),
        asked => wait(asked, ACT_LIMIT, Some(busy)),
    };
    let status = || session.GetPlaybackInfo().ok()?.PlaybackStatus().ok();
    match did {
        Some(true) => Did::Done,
        // A player that is paused can say no to being paused.
        Some(false)
            if wanted.is_some_and(|wanted| status().is_some_and(|s| is_so(wanted, s.0))) =>
        {
            Did::Done
        }
        Some(false) => Did::Refused,
        None => Did::Unknown,
    }
}

/// Whether a player that has this status plays, or doesn't, as it `is_to`. While it opens or changes nobody can say.
fn is_so(is_to: bool, status: i32) -> bool {
    match is_to {
        true => status == 4,
        // It has stopped, or is paused.
        false => matches!(status, 3 | 5),
    }
}

fn run(
    tracks: &watch::Sender<Option<Track>>,
    events: &mpsc::Receiver<Wake>,
    wake: &Sender<Wake>,
    stop: &AtomicBool,
    busy: &super::Busy,
) {
    // SAFETY: keeps the process's multithreaded COM apartment alive for good, once, so there is nothing to undo per thread.
    static COM: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !COM.get_or_init(|| unsafe { CoIncrementMTAUsage() }.is_ok()) {
        return;
    }
    // The system's media controls can be slow to answer, or not up yet at sign-in: asked again after a growing wait.
    let mut tries = 0u32;
    let mut manager = loop {
        if let Some(manager) =
            busy.call(|| wait(Manager::RequestAsync(), CALL_LIMIT * 2, Some(busy)))
        {
            break manager;
        }
        let until = std::time::Instant::now()
            + Duration::from_secs(5 << tries.min(4)).min(Duration::from_secs(60));
        tries += 1;
        while std::time::Instant::now() < until {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(IDLE);
        }
    };
    let mut manager_token = manager.CurrentSessionChanged(&waker(wake)).ok();
    let mut followed: Option<Followed> = None;
    let mut covers = Covers::default();
    let mut failed = false;
    let mut held = Held::default();
    let mut renewal = Renewal::new(wake::count());
    let mut acts = Vec::new();
    let _ = wake.send(Wake::Changed);
    while !stop.load(Ordering::SeqCst) {
        match events.recv_timeout(IDLE) {
            Ok(first) => {
                std::thread::sleep(SETTLE);
                // A command that waited longer than STALE is not carried out.
                for wake in std::iter::once(first).chain(events.try_iter()) {
                    if let Wake::Act(a, at, hears) = wake {
                        acts.push((a, at, hears));
                    }
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if renewal.is_due(Instant::now(), wake::count()) {
                    let new =
                        busy.call(|| wait(Manager::RequestAsync(), CALL_LIMIT * 2, Some(busy)));
                    // Without new ones the old ones are read once more: a player that is gone doesn't stay on the screen.
                    if let Some(new) = new {
                        if let Some(token) = manager_token.take() {
                            let _ = manager.RemoveCurrentSessionChanged(token);
                        }
                        manager_token = new.CurrentSessionChanged(&waker(wake)).ok();
                        manager = new;
                        renewal.came();
                    }
                } else if !(failed || covers.track.pending()) {
                    continue;
                }
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        let current = busy.call(|| manager.GetCurrentSession().ok());
        let present = current.is_some();
        let current_id = busy.call(|| current.as_ref().map(|s| text(s.SourceAppUserModelId())));
        let id = current_id.clone();
        let same = followed
            .as_ref()
            .zip(current.as_ref())
            .is_some_and(|(f, c)| f.session == *c && Some(&f.id) == current_id.as_ref());
        if !same || failed {
            // The old handlers go before the new ones come.
            drop(followed.take());
            followed = busy.call(|| {
                current
                    .zip(current_id)
                    .and_then(|(s, id)| Followed::new(s, id, wake).ok())
            });
        }
        for (a, at, hears) in acts.drain(..) {
            // Those before it can have taken long. Nobody hears of it then, and that says it.
            if at.elapsed() > STALE || hears.as_ref().is_some_and(Hears::is_gone) {
                continue;
            }
            let did = match &followed {
                // It was meant for what was shown, and that is of another player.
                Some(f) if matches!(a, Act::Seek(_)) && !held.is_of(Some(&f.id)) => Did::Refused,
                Some(f) => for_program(a, &f.id, |a| busy.call(|| act(&f.session, a, busy))),
                None if present => Did::Unknown,
                None => Did::Not,
            };
            hears.into_iter().for_each(|hears| hears.tell(did));
        }
        let read = followed
            .as_ref()
            .and_then(|f| busy.call(|| read(&f.session, &f.id, &mut covers, busy)));
        // A session that is there but cannot be followed or read is tried again after a second. What was shown stays for a while, if it is
        // of the same player.
        failed = present && read.is_none();
        renewal.read(read.is_some(), Instant::now());
        if !present {
            covers = Covers::default();
        }
        if !held.read(id.as_deref(), read.is_some(), Instant::now()) || read.is_some() {
            tracks.send_if_modified(|now| {
                if *now == read {
                    return false;
                }
                *now = read;
                true
            });
        }
    }
    drop(followed);
    if let Some(token) = manager_token {
        let _ = manager.RemoveCurrentSessionChanged(token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_apple_music_has_the_album_behind_the_artist() {
        const APPLE: &str = "AppleInc.AppleMusicWin_nzyj5cx40ttqa!App";
        let of = |id: &str, artist: &str, album: &str| parted(id, artist.into(), album.into());
        let is = |artist: &str, album: &str| (artist.to_string(), album.to_string());
        let both = of(APPLE, "Low Tide — Harbour Lights - EP", "");
        assert_eq!(both, is("Low Tide", "Harbour Lights - EP"));
        for (id, artist, album) in [
            ("Spotify.exe", "Low — Tide", ""),
            (APPLE, "Low — Tide", "Harbour Lights"),
            (APPLE, "Low-Tide", ""),
            (APPLE, "Low — Tide — Harbour Lights", ""),
            (APPLE, "Low Tide — ", ""),
        ] {
            assert_eq!(of(id, artist, album), is(artist, album), "{id} {artist}");
        }
    }

    #[test]
    fn a_player_that_is_paused_already_is_as_it_was_wanted() {
        let is = |is_to| (0..6).filter(|s| is_so(is_to, *s)).collect::<Vec<_>>();
        assert_eq!((is(true), is(false)), (vec![4], vec![3, 5]));
    }

    #[test]
    fn what_was_read_of_a_player_goes_with_it_and_doesnt_stay_for_ever() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut held = Held::default();
        assert!(held.read(Some("song"), true, at(0)));
        assert!(held.read(Some("song"), false, at(1)) && held.is_of(Some("song")));
        assert!(!held.read(Some("video"), false, at(2)), "it is another one");
        assert!(!held.is_of(Some("video")));
        assert!(!held.read(Some("video"), false, at(3)));
        assert!(held.read(Some("video"), true, at(4)));
        assert!(held.read(Some("video"), false, at(5)));
        assert!(held.read(Some("video"), false, at(14)));
        assert!(!held.read(Some("video"), false, at(15)));
        assert!(!held.read(None, false, at(16)), "no player is open");
    }

    #[test]
    fn media_controls_that_know_of_nothing_are_asked_for_again_later_each_time() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        // Looked at each second with nothing there: at which seconds they are asked for again.
        let asked = |renewal: &mut Renewal, from: u64, to: u64| {
            let is_due = |second: &u64| {
                let is_due = renewal.is_due(at(*second), 0);
                renewal.read(false, at(*second));
                is_due
            };
            (from..to).filter(is_due).collect::<Vec<_>>()
        };
        let mut renewal = Renewal::new(0);
        renewal.read(true, at(0));
        assert!(!renewal.is_due(at(1000), 0), "a player is there");
        renewal.read(false, at(1000));
        assert_eq!(asked(&mut renewal, 1000, 1400), [1030, 1090, 1210, 1330]);
        renewal.came();
        renewal.read(true, at(1400));
        assert_eq!(asked(&mut renewal, 1401, 1440), [1431]);
        assert!(renewal.is_due(at(1441), 1), "the PC woke up");
        // They don't come so soon after that, and the old ones still say what played before.
        let mut asked = Vec::new();
        for second in 1442..1600 {
            renewal.read(true, at(second));
            if renewal.is_due(at(second), 1) {
                asked.push(second);
            }
        }
        assert_eq!(asked, [1471, 1531]);
        renewal.came();
        renewal.read(true, at(1600));
        assert!(!renewal.is_due(at(9000), 1));
    }

    #[test]
    fn windows_takes_a_picture_apart_for_its_colour() {
        // SAFETY: as in `run`: it keeps COM there for this process, and nothing has to be undone.
        assert!(unsafe { CoIncrementMTAUsage() }.is_ok());
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, 300, 200);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer
            .write_image_data(&[200, 40, 40].repeat(300 * 200))
            .unwrap();
        writer.finish().unwrap();
        let busy = super::super::Busy::new();
        let pixels = small(&bytes, &busy).expect("it is a picture");
        assert_eq!(pixels.len(), (SMALL * SMALL * 4) as usize);
        assert_eq!(tint::of(&pixels).as_deref(), Some("#c82828"));
        assert!(small(b"no picture", &busy).is_none());
    }
}
