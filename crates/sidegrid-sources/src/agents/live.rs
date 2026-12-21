//! The sessions of Claude Code that run now, as it writes them itself: `~/.claude/sessions/<process>.json`. Only which session it is, its
//! project, and whether it is at work are read.
use super::files;
use serde::Deserialize;
use sidegrid_agent::event::Now;
use sidegrid_agent::home::project;
use sidegrid_agent::signed::name_of;
use std::path::Path;

pub struct Live {
    pub session: String,
    pub project: Option<String>,
    pub now: Now,
    /// When it said so, in ms.
    pub at: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    pid: u32,
    session_id: String,
    #[serde(default)]
    cwd: String,
    status: Option<String>,
    updated_at: Option<f64>,
}

/// More than one is never this large.
const LARGEST: u64 = 64 * 1024;
const MOST: usize = 200;

#[cfg(windows)]
fn runs(process: u32) -> bool {
    crate::win::names::path_of(process).is_some()
}

#[cfg(not(windows))]
fn runs(_: u32) -> bool {
    false
}

pub fn sessions(home: &Path) -> Vec<Live> {
    let folder = home.join(".claude").join("sessions");
    let read = |file: files::File| {
        if file.size > LARGEST || file.path.extension().is_none_or(|e| e != "json") {
            return None;
        }
        let one: Written = serde_json::from_slice(&std::fs::read(&file.path).ok()?).ok()?;
        runs(one.pid).then(|| Live {
            session: name_of(&one.session_id),
            project: project(&one.cwd),
            now: match one.status.as_deref() {
                Some("busy") => Now::Working,
                Some("waiting") => Now::Waiting,
                _ => Now::Idle,
            },
            at: one.updated_at.filter(|at| *at > 0.0).map(|at| at as u64),
        })
    };
    let all = files::within(home, &folder, 0);
    all.into_iter().take(MOST).filter_map(read).collect()
}
