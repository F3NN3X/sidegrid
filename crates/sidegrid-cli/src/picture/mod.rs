//! `sidegrid picture`: a picture of each theme, widget and page of a package, drawn by the engine itself with made-up values in the PC's own
//! Edge, and what can be seen to be wrong on them.
mod edge;
mod jobs;
mod report;
mod shut;

use edge::{Drawn, draw};
use jobs::{Job, Kind, Package};
use sidegrid_formats::{Finding, Report};
use std::borrow::Cow;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

/// So many are drawn side by side.
const AT_ONCE: usize = 4;

/// The page they are drawn on, whole.
fn page() -> Result<Cow<'static, str>, String> {
    #[cfg(not(debug_assertions))]
    return Ok(include_str!(concat!(env!("OUT_DIR"), "/page.html")).into());
    #[cfg(debug_assertions)]
    fs::read_to_string(env!("PICTURE_PAGE"))
        .map(Cow::from)
        .map_err(|e| format!("{}: {e}. Run npm run build first.", env!("PICTURE_PAGE")))
}

/// Draws them, and gives what came of each in the same order. After Ctrl+C no new one is begun.
fn drawn(edge: &Path, page: &str, jobs: &[Job], out: &Path) -> Vec<Drawn> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..AT_ONCE.min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i).filter(|_| !shut::is_stopped()) else {
                        return;
                    };
                    let to = out.join(&job.file);
                    // One of an earlier run would say that this is how it looks now.
                    let _ = fs::remove_file(&to);
                    let one = draw(edge, &job.page(page), job.size(), &to);
                    let mut done = done.lock().unwrap_or_else(PoisonError::into_inner);
                    done.push((i, one));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(PoisonError::into_inner);
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, one)| one).collect()
}

/// What is there after a run.
#[derive(Default)]
struct Made {
    files: Vec<String>,
    findings: Vec<Finding>,
    /// Why there is no picture of some, when Edge says nothing at all.
    failed: Vec<String>,
}

impl Made {
    fn take(&mut self, jobs: &[Job], drawn: Vec<Drawn>) {
        for (job, drawn) in jobs.iter().zip(drawn) {
            match drawn {
                Drawn::Done(told) => {
                    self.files.push(job.file.clone());
                    self.findings.extend(report::findings(job, &told));
                }
                Drawn::Hung(at) => {
                    let problem =
                        format!("it never came to an end and was stopped. It hung at: {at}");
                    let fix = "make it simpler: something in it is too much to draw";
                    self.findings.push(report::without(job, &problem, fix));
                }
                Drawn::Failed(why) => {
                    let problem = format!("there is no picture of it: {why}");
                    self.findings.push(report::without(job, &problem, ""));
                    self.failed.push(why);
                }
                Drawn::Stopped => {}
            }
        }
    }
}

/// Which parts are asked for: all of them, or the one with this name, which can be written with its folder.
fn chosen(package: &Package, only: Option<&str>) -> Result<Vec<(Kind, String)>, String> {
    let all = package.names();
    let Some(only) = only else {
        return Ok(all);
    };
    let place = |(kind, name): &(Kind, String)| format!("{}/{name}", kind.folder());
    let fits = |one: &&(Kind, String)| one.1 == only || place(one) == only.replace('\\', "/");
    let found: Vec<_> = all.iter().filter(fits).cloned().collect();
    if found.is_empty() {
        let places: Vec<_> = all.iter().map(place).collect();
        return Err(format!(
            "there is no {only} in it. It has: {}",
            places.join(", ")
        ));
    }
    Ok(found)
}

/// Draws what is in this folder, which was checked, and puts the pictures into `out`. Gives the report and the pictures, or why it could
/// not look.
pub fn picture(
    root: &Path,
    id: &str,
    only: Option<&str>,
    out: &Path,
) -> Result<(Report, Vec<String>), String> {
    let package = Package::read(root, id);
    let wanted = chosen(&package, only)?;
    if wanted.is_empty() {
        return Err("there is no theme, widget or screen in it to draw".to_string());
    }
    let page = page()?;
    let edge = edge::find()
        .ok_or("Microsoft Edge is not on this PC, and the pictures are drawn with it")?;
    shut::begin().map_err(|e| format!("cannot make sure that Edge ends with this command: {e}"))?;
    fs::create_dir_all(out).map_err(|e| format!("cannot make {}: {e}", out.display()))?;

    let mut made = Made::default();
    let mut theme = package.own_theme();
    // The themes first: one that hangs would take every widget that wears it along.
    let (themes, others): (Vec<_>, Vec<_>) =
        wanted.iter().partition(|(kind, _)| *kind == Kind::Theme);
    for part in [themes, others] {
        let mut jobs = Vec::new();
        for (kind, name) in part {
            let why = |why| format!("{}/{name}: {why}", kind.folder());
            jobs.extend(package.jobs(*kind, name, theme).map_err(why)?);
        }
        let all = drawn(&edge, &page, &jobs, out);
        let hangs = |(job, one): (&Job, &Drawn)| {
            job.kind == Kind::Theme && Some(&job.name) == theme && matches!(one, Drawn::Hung(_))
        };
        if jobs.iter().zip(&all).any(hangs) {
            theme = None;
        }
        made.take(&jobs, all);
        if shut::is_stopped() {
            return Err("Stopped. The pictures that were done are there.".to_string());
        }
    }
    if made.files.is_empty() && made.failed.len() == made.findings.len() {
        let why = made.failed.first().map_or("", String::as_str);
        return Err(format!("Edge draws nothing here: {why}"));
    }
    let report = Report {
        package: id.to_string(),
        findings: made.findings,
        access: Vec::new(),
        moves: false,
    };
    Ok((report, made.files))
}
