//! `sidegrid picture --sweep`: every widget and preset at many sizes, and which of those are odd. It keeps no pictures.
use super::edge::Drawn;
use super::jobs::{Beside, Job, Package};
use super::{begin, drawn, guests, shut, widgets};
use serde::Deserialize;
use std::cmp::Reverse;
use std::path::Path;

/// So many sizes are named in one line.
const PLACES: usize = 4;

/// What the page says of one widget, as web/picture/sweep.tsx has it.
#[derive(Deserialize)]
struct Told {
    cards: usize,
    odd: Vec<Odd>,
}
#[derive(Deserialize)]
struct Odd {
    what: String,
    preset: String,
    at: Vec<String>,
    of: String,
}

/// The kinds, the worst first, and what each is called.
const KINDS: [(&str, &str); 3] = [
    ("too small", "\"Too small\" where a smaller card has room"),
    ("cut", "Something has no room where it is"),
    ("less", "Wider or higher, and shows less"),
];

fn line(job: &Job, odd: &Odd) -> String {
    let more = odd.at.len().saturating_sub(PLACES);
    let mut at = odd.at[..odd.at.len() - more].join(", ");
    if more > 0 {
        at = format!("{at} and {more} more");
    }
    let (name, theme) = (&job.name, &job.file);
    format!(
        "  {:>3}  {name}, {}, {theme}: {at}. {}\n",
        odd.at.len(),
        odd.preset,
        odd.of
    )
}

/// Measures them, and gives the list: each kind with the most sizes first.
pub fn sweep(
    root: &Path,
    id: &str,
    beside: Beside<'_>,
    only: Option<&str>,
    themes: &[&Path],
) -> Result<String, String> {
    let package = Package::read(root, id, beside);
    let wanted = widgets(&package, only)?;
    let guests = guests(themes)?;
    let (page, edge) = begin()?;
    let worn = || [None].into_iter().chain(guests.iter().map(Some));
    let jobs: Vec<Job> = wanted
        .iter()
        .flat_map(|name| worn().flat_map(|guest| package.sweep(name, guest)))
        .collect();
    let all = drawn(&edge, &page, &jobs, None);
    if shut::is_stopped() {
        return Err("Stopped.".to_string());
    }
    let (mut cards, mut odd, mut failed) = (0, Vec::new(), Vec::new());
    for (job, one) in jobs.iter().zip(all) {
        let mut fails = |why: String| failed.push(format!("  {}, {}: {why}\n", job.name, job.file));
        match one {
            Drawn::Done(told) => match serde_json::from_value::<Told>(told["problems"].clone()) {
                Ok(told) => {
                    cards += told.cards;
                    odd.extend(told.odd.into_iter().map(|one| (job, one)));
                }
                Err(why) => fails(why.to_string()),
            },
            Drawn::Hung(at) => fails(format!("it hung at {at}")),
            Drawn::Failed(why) => fails(why),
            Drawn::Stopped => {}
        }
    }
    if failed.len() == jobs.len() {
        return Err(format!("nothing could be measured:\n{}", failed.concat()));
    }
    odd.sort_by_key(|(_, one)| Reverse(one.at.len()));
    let mut text = format!("{cards} cards of {} widgets measured.\n", wanted.len());
    for (kind, title) in KINDS {
        let of: Vec<_> = odd.iter().filter(|(_, one)| one.what == kind).collect();
        let sizes: usize = of.iter().map(|(_, one)| one.at.len()).sum();
        text.push_str(&format!("\n{title}: {sizes} cards\n"));
        text.extend(of.iter().map(|(job, one)| line(job, one)));
    }
    if !failed.is_empty() {
        text.push_str(&format!("\nNot measured:\n{}", failed.concat()));
    }
    Ok(text)
}
