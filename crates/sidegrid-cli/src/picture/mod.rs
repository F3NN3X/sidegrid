//! `sidegrid picture`: a picture of each theme, widget and page of a package, drawn by the engine itself with made-up values in the PC's own
//! Edge, and what can be seen to be wrong on them.
mod edge;
mod jobs;
mod place;
mod report;
pub mod shut;
mod sweep;

pub use sweep::sweep;

use edge::{Drawn, Page, draw};
pub use jobs::Beside;
use jobs::{Guest, Job, Kind, Package};
use place::Place;
use serde_json::Value;
use sidegrid_formats::{Finding, Report};
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread;

/// So many are drawn side by side at most, and no more than half of the processors: each is a whole browser.
const AT_ONCE: usize = 4;

fn at_once() -> usize {
    let processors = thread::available_parallelism().map_or(1, |n| n.get());
    (processors / 2).clamp(1, AT_ONCE)
}

/// The page they are drawn on, whole.
fn page() -> Result<Cow<'static, str>, String> {
    #[cfg(not(debug_assertions))]
    return Ok(include_str!(concat!(env!("OUT_DIR"), "/page.html")).into());
    #[cfg(debug_assertions)]
    fs::read_to_string(env!("PICTURE_PAGE"))
        .map(Cow::from)
        .map_err(|e| format!("{}: {e}. Run npm run build first.", env!("PICTURE_PAGE")))
}

/// Draws them, and gives what came of each in the same order. After Ctrl+C no new one is begun. Without a folder there are no pictures.
fn drawn(edge: &Path, page: &str, jobs: &[Job], out: Option<&Path>) -> Vec<Drawn> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(Vec::new());
    thread::scope(|scope| {
        for _ in 0..at_once().min(jobs.len()) {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(job) = jobs.get(i).filter(|_| !shut::is_stopped()) else {
                        return;
                    };
                    let to = out.map(|out| out.join(&job.file));
                    if let Some(to) = &to {
                        // One of an earlier run would say that this is how it looks now.
                        let _ = fs::remove_file(to);
                    }
                    let asked = Page {
                        text: &job.page(page),
                        size: job.size(),
                        moves: job.moves(),
                        to: to.as_deref(),
                    };
                    let one = draw(edge, &asked);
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

/// The page and the browser, once nothing of it can stay behind.
fn begin() -> Result<(Cow<'static, str>, PathBuf), String> {
    let page = page()?;
    let edge = edge::find()
        .ok_or("Microsoft Edge is not on this PC, and the pictures are drawn with it")?;
    shut::begin().map_err(|e| format!("cannot make sure that Edge ends with this command: {e}"))?;
    Ok((page, edge))
}

/// What is there after a run.
#[derive(Default)]
struct Made {
    files: Vec<String>,
    findings: Vec<Finding>,
    /// For each picture, on how many of its cards there is something of each kind.
    counts: Vec<(String, BTreeMap<String, usize>)>,
    /// Why there is no picture of some, when Edge says nothing at all.
    failed: Vec<String>,
}

impl Made {
    fn take(&mut self, jobs: &[Job], drawn: Vec<Drawn>) {
        for (job, drawn) in jobs.iter().zip(drawn) {
            match drawn {
                Drawn::Done(told) => {
                    self.files.push(job.file.clone());
                    match report::said(&told) {
                        Ok(all) => {
                            self.counts
                                .push((job.file.clone(), report::counts(job, &all)));
                            self.findings.extend(report::findings(job, &all));
                        }
                        Err(why) => self.findings.push(report::without(job, &why, "")),
                    }
                }
                Drawn::Hung(at) => {
                    let problem = format!("Preview timed out at {at}.");
                    let fix = "simplify the drawing and retry";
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

    fn is_there(&self) -> Result<(), String> {
        if self.files.is_empty() && self.failed.len() == self.findings.len() {
            let why = self.failed.first().map_or("", String::as_str);
            return Err(format!("Edge couldn't render the preview. {why}"));
        }
        Ok(())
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
            "No {only} found. Available items: {}",
            places.join(", ")
        ));
    }
    Ok(found)
}

/// Draws what is in this folder, which was checked, and puts the pictures into `out`, or into one beside it while another command draws
/// into that. Gives the report, the pictures and their folder, or why it could not look.
pub fn picture(
    root: &Path,
    id: &str,
    beside: Beside<'_>,
    only: Option<&str>,
    out: &Path,
) -> Result<(Report, Vec<String>, PathBuf), String> {
    let package = Package::read(root, id, beside);
    let wanted = chosen(&package, only)?;
    if wanted.is_empty() {
        return Err("Choose a package containing a theme, widget or screen.".to_string());
    }
    let (page, edge) = begin()?;
    let place = Place::take(out)?;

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
        let all = drawn(&edge, &page, &jobs, Some(&place.folder));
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
    made.is_there()?;
    let report = Report {
        package: id.to_string(),
        findings: made.findings,
        access: Vec::new(),
        moves: false,
    };
    Ok((report, made.files, place.folder.clone()))
}

/// What a package has to draw, for whoever draws it elsewhere than in Edge.
pub struct Drawings {
    page: Cow<'static, str>,
    jobs: Vec<Job>,
}

impl Drawings {
    /// Of a package that was checked.
    pub fn of(
        root: &Path,
        id: &str,
        beside: Beside<'_>,
        only: Option<&str>,
    ) -> Result<Self, String> {
        let package = Package::read(root, id, beside);
        let mut jobs = Vec::new();
        for (kind, name) in chosen(&package, only)? {
            let why = |why| format!("{}/{name}: {why}", kind.folder());
            jobs.extend(
                package
                    .jobs(kind, &name, package.own_theme())
                    .map_err(why)?,
            );
        }
        if jobs.is_empty() {
            return Err("There is no theme, widget or screen in it to draw.".to_string());
        }
        Ok(Self {
            page: page()?,
            jobs,
        })
    }

    pub fn count(&self) -> usize {
        self.jobs.len()
    }

    /// Where it lies in the package, and which page of a screen it is.
    pub fn title(&self, i: usize) -> String {
        let job = &self.jobs[i];
        match job.file.split('.').collect::<Vec<_>>()[..] {
            [_, page, _] => format!("{}, page {page}", job.place()),
            _ => job.place(),
        }
    }

    pub fn size(&self, i: usize) -> (u32, u32) {
        self.jobs[i].size()
    }

    pub fn page(&self, i: usize) -> String {
        self.jobs[i].page(&self.page)
    }

    /// What the page said of it, in words.
    pub fn findings(&self, i: usize, told: &Value) -> Vec<Finding> {
        let job = &self.jobs[i];
        match told["failed"].as_str() {
            Some(why) => vec![report::without(job, &format!("it isn't drawn: {why}"), "")],
            None => match report::said(told) {
                Ok(all) => report::findings(job, &all),
                Err(why) => vec![report::without(job, &why, "")],
            },
        }
    }
}

/// The names of the widgets that are asked for.
fn widgets(package: &Package, only: Option<&str>) -> Result<Vec<String>, String> {
    let wanted = chosen(package, only)?.into_iter();
    let wanted: Vec<_> = wanted
        .filter_map(|(kind, name)| (kind == Kind::Widget).then_some(name))
        .collect();
    if wanted.is_empty() {
        return Err("Use --in and --sweep with a package that contains a widget.".to_string());
    }
    Ok(wanted)
}

/// The themes beside Classic that widgets are drawn in.
fn guests(themes: &[&Path]) -> Result<Vec<Guest>, String> {
    let mut guests: Vec<Guest> = Vec::new();
    for folder in themes {
        let guest = Guest::read(folder)?;
        if guest.name == "classic" || guests.iter().any(|one| one.name == guest.name) {
            return Err(format!(
                "\"{}\" is drawn already: give each theme once, and Classic not at all",
                guest.name
            ));
        }
        guests.push(guest);
    }
    Ok(guests)
}

/// Each widget in Classic and in each of these themes, with every preset: a picture for each widget and theme in `out`, and one list of
/// what can be seen to be wrong, which is given back and lies beside them.
pub fn report(
    root: &Path,
    id: &str,
    beside: Beside<'_>,
    only: Option<&str>,
    themes: &[&Path],
    out: &Path,
) -> Result<(String, PathBuf), String> {
    let package = Package::read(root, id, beside);
    let wanted = widgets(&package, only)?;
    let guests = guests(themes)?;
    let (page, edge) = begin()?;
    let place = Place::take(out)?;
    let worn = || [None].into_iter().chain(guests.iter().map(Some));
    let jobs: Vec<Job> = wanted
        .iter()
        .flat_map(|name| worn().map(|guest| package.presets(name, guest)))
        .collect();
    let mut made = Made::default();
    made.take(&jobs, drawn(&edge, &page, &jobs, Some(&place.folder)));
    if shut::is_stopped() {
        return Err("Stopped. The pictures that were done are there.".to_string());
    }
    made.is_there()?;
    let text = Report {
        package: id.to_string(),
        findings: made.findings,
        access: Vec::new(),
        moves: false,
    }
    .to_text();
    let list = format!("{text}\n{}", report::summary(&made.counts));
    fs::write(place.folder.join("list.txt"), &list)
        .map_err(|e| format!("cannot write list.txt: {e}"))?;
    Ok((list, place.folder.clone()))
}
