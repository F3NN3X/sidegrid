//! Headlines from the feeds (RSS and Atom) whose addresses the user typed, asked every quarter of an hour, and only while something uses
//! them. An address can hold a key, so it stands in no value, no error and no log, and neither does a link of a feed.
mod feed;
#[cfg(test)]
mod tests;

use crate::connection::{Connection, Secret};
use crate::host::{Context, Run, Source};
use crate::net::{Answer, Net, Reach, Validators};
use crate::reading::{Reading, State, Stop};
use crate::ticker::every;
use feed::{Entry, NO_FEED, read};
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::time::Instant;
use url::Url;

const LIMIT: usize = 2_000_000;
const FETCH: Duration = Duration::from_secs(15 * 60);
/// So many are asked at once, and there can be so many.
const AT_ONCE: usize = 3;
const MOST: usize = 12;
/// So many headlines there are of all feeds together. Each has its share of them, so a busy one leaves room for the others.
const ROWS: usize = 150;
const EACH: usize = 40;
/// Reading one takes a moment. One that takes longer is given up, and holds up no other.
const READS: Duration = Duration::from_secs(5);
/// A feed that has given no good answer for so long is gone, and its headlines with it. As `keep` in source.json.
const KEEP: Duration = Duration::from_secs(3 * 60 * 60);
const LOOK: Duration = Duration::from_secs(1);
const ACCEPT: &str =
    "application/rss+xml, application/atom+xml, application/xml;q=0.9, text/xml;q=0.9";
const NO_LINK: &str = "Enter the address of an RSS or Atom feed.";
const TOO_MANY: &str = "Sidegrid reads up to 12 news feeds. Remove one to use this one.";
const UNSEEN: &str = "Updates while a display shows it.";

/// With what it asks: a test has one of its own.
#[derive(Default)]
pub struct News(Option<Arc<Net>>);

impl Source for News {
    fn id(&self) -> &'static str {
        "news"
    }

    fn declares(&self) -> &'static [&'static str] {
        &["news"]
    }

    fn run<'a>(&'a self, context: &'a Context) -> Run<'a> {
        Box::pin(async move {
            let net = self.0.clone().map_or_else(Net::shared, Ok);
            let net = net.map_err(|why| Stop::new("news.client", why))?;
            serve(context, net).await
        })
    }
}

/// One feed, and what came of asking for it.
struct Paper {
    id: String,
    title: String,
    address: Option<Secret>,
    saves: u64,
    /// Somebody saved it, and waits to see whether it works.
    by_person: bool,
    known: Option<Validators>,
    feed: Option<feed::Feed>,
    due: Instant,
    /// Since when it gives no good answer.
    failing: Option<Instant>,
    is_out: bool,
    why: Option<String>,
}

impl Paper {
    fn new(connection: Connection, by_person: bool) -> Self {
        Self {
            id: connection.id,
            title: connection.title,
            address: connection.address,
            saves: connection.saves,
            by_person,
            known: None,
            feed: None,
            due: Instant::now(),
            failing: None,
            is_out: false,
            why: None,
        }
    }

    /// What it calls itself, which is what people know it by.
    fn name(&self) -> &str {
        let own = self.feed.as_ref().and_then(|feed| feed.name.as_deref());
        own.unwrap_or(&self.title)
    }

    fn state(&self) -> State {
        match (&self.why, &self.feed) {
            (Some(why), _) => State::Stopped {
                code: "news.fetch".into(),
                say: why.clone(),
            },
            (None, None) if self.is_out => State::Waiting,
            (None, None) => State::Ok {
                note: Some(UNSEEN.into()),
            },
            (None, Some(_)) => State::Ok { note: None },
        }
    }
}

/// None: it is as it was.
type Fetched = Result<Option<(feed::Feed, Validators)>, (String, Duration)>;

/// Asks for a feed. After a failure: why, and how long until it is tried again.
async fn fetch(
    net: &Net,
    address: Option<Secret>,
    known: Option<Validators>,
    by_person: bool,
) -> Fetched {
    let url = address.and_then(|address| Url::parse(address.expose()).ok());
    let url = url.ok_or_else(|| (NO_LINK.to_string(), FETCH))?;
    let answer = if by_person {
        net.get_now(&url, Reach::Typed, ACCEPT, known.as_ref(), LIMIT)
            .await
    } else {
        net.get(&url, Reach::Typed, ACCEPT, known.as_ref(), LIMIT)
            .await
    };
    let answer = answer.map_err(|fail| (fail.plain(), net.waiting(&url).unwrap_or(FETCH)))?;
    let Answer::New(got) = answer else {
        return Ok(None);
    };
    let now = now();
    let feed = tokio::task::spawn_blocking(move || {
        read(&got.body, now, EACH, std::time::Instant::now() + READS)
    })
    .await;
    let feed = feed.unwrap_or(Err(NO_FEED));
    let feed = feed.map_err(|why| (why.to_string(), FETCH))?;
    Ok(Some((feed, got.validators)))
}

/// Asks once for a feed that isn't saved.
pub(crate) async fn attempt(connection: &Connection) -> Result<(), String> {
    let net = Net::shared()?;
    let done = fetch(&net, connection.address.clone(), None, true).await;
    done.map(|_| ()).map_err(|(why, _)| why)
}

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| since.as_millis() as i64)
}

/// The feeds that are saved. One that is there already goes on with what it has, and saved again it is asked right away.
fn papers_of(context: &Context, mut old: Vec<Paper>, is_start: bool) -> Vec<Paper> {
    let mut papers = Vec::new();
    for connection in context.connections() {
        if papers.len() == MOST {
            let (code, say) = ("news.most".to_string(), TOO_MANY.to_string());
            context.connection(&connection.id, State::Stopped { code, say });
            continue;
        }
        let is_it = |p: &Paper| p.id == connection.id && p.address == connection.address;
        let paper = match old.iter().position(is_it).map(|at| old.swap_remove(at)) {
            Some(paper) if paper.saves == connection.saves => Paper {
                title: connection.title,
                ..paper
            },
            Some(paper) => Paper {
                known: paper.known,
                feed: paper.feed,
                failing: paper.failing,
                ..Paper::new(connection, true)
            },
            None => Paper::new(connection, !is_start),
        };
        papers.push(paper);
    }
    papers
}

/// Its time, where it leads and which feed it is of, and what is said of it.
type Row = (Option<i64>, Option<(u64, usize)>, Value);

/// All headlines, newest first. None until one feed has answered: that is not the same as none. An article that another feed has too is
/// `again` the second time: who shows all feeds leaves it out, and who shows only that feed doesn't.
fn rows(papers: &[Paper]) -> Value {
    if papers.iter().all(|paper| paper.feed.is_none()) {
        return Value::Null;
    }
    let share = EACH.min(ROWS / papers.len().max(1));
    let of = |(of, paper): (usize, &Paper)| -> Vec<Row> {
        let entries = paper.feed.iter().flat_map(|feed| &feed.entries).take(share);
        let links: Vec<u64> = entries.clone().filter_map(|entry| entry.link).collect();
        let row = |entry: &Entry| {
            json!({
                "id": format!("{}:{}", paper.id, entry.id), "feed": paper.id, "source": paper.name(),
                "title": entry.title, "text": entry.text, "at": entry.at,
            })
        };
        entries
            .map(|entry| {
                // Each entry of a status page leads to the same page, so that says nothing of the article.
                let link = entry
                    .link
                    .filter(|link| links.iter().filter(|one| *one == link).count() == 1);
                (entry.at, link.map(|link| (link, of)), row(entry))
            })
            .collect()
    };
    let mut all: Vec<_> = papers.iter().enumerate().flat_map(of).collect();
    all.sort_by_key(|(at, ..)| std::cmp::Reverse(*at));
    // Which feed had it first.
    let mut first = HashMap::new();
    let marked = |(_, link, mut row): Row| {
        let is_again = link.is_some_and(|(link, of)| *first.entry(link).or_insert(of) != of);
        row["again"] = is_again.into();
        row
    };
    all.into_iter().map(marked).collect()
}

/// Whether the last answer of any of them was a good one. Otherwise nothing says that what is there is still so.
fn is_alive(papers: &[Paper]) -> bool {
    papers.iter().any(|p| p.feed.is_some() && p.why.is_none())
}

/// `is_new`: the feeds themselves changed, so what is there of others goes.
fn publish(context: &Context, papers: &[Paper], is_new: bool) {
    let feeds = papers
        .iter()
        .map(|paper| json!({ "id": paper.id, "name": paper.name() }));
    let feeds = Reading::new("news.feeds", feeds.collect::<Value>());
    context.publish(vec![feeds]);
    // Said again it would count as new, and stay for as long as a feed is gone.
    if is_new || is_alive(papers) {
        context.publish(vec![Reading::new("news.list", rows(papers))]);
    }
    let failed = papers.iter().filter(|paper| paper.why.is_some()).count();
    context.state(if failed > 0 && failed == papers.len() {
        State::Stopped {
            code: "news.fetch".into(),
            say: "The news feeds could not be updated. Check them in Data sources.".into(),
        }
    } else {
        let note = (failed > 0).then(|| "Some news feeds could not be updated.".into());
        State::Ok { note }
    });
    for paper in papers {
        context.connection(&paper.id, paper.state());
    }
}

async fn serve(context: &Context, net: Arc<Net>) -> Result<(), Stop> {
    let mut papers = papers_of(context, Vec::new(), true);
    let mut out = FuturesUnordered::new();
    let mut looks = every(LOOK);
    // Said again now and then, because what is still so gets old otherwise.
    let mut said = Instant::now();
    publish(context, &papers, true);
    loop {
        tokio::select! {
            _ = looks.tick() => {}
            () = context.stopped() => return Ok(()),
            () = context.changed() => {
                papers = papers_of(context, papers, false);
                publish(context, &papers, true);
            }
            Some((id, saves, address, fetched)) = out.next() => {
                // One that was saved again or removed meanwhile is another one.
                let is_it = |paper: &&mut Paper| {
                    paper.id == id && paper.saves == saves && paper.address == address
                };
                let Some(paper) = papers.iter_mut().find(is_it) else { continue };
                let fetched: Fetched = fetched;
                paper.is_out = false;
                match fetched {
                    Ok(new) => {
                        if let Some((feed, known)) = new {
                            (paper.feed, paper.known) = (Some(feed), Some(known));
                        }
                        (paper.due, paper.why) = (Instant::now() + FETCH, None);
                        paper.failing = None;
                    }
                    Err((why, wait)) => {
                        (paper.due, paper.why) = (Instant::now() + wait, Some(why));
                        let since = *paper.failing.get_or_insert_with(Instant::now);
                        if since.elapsed() >= KEEP {
                            paper.feed = None;
                        }
                    }
                }
                publish(context, &papers, false);
                said = Instant::now();
            }
        }
        if said.elapsed() >= LOOK * 60 {
            said = Instant::now();
            if is_alive(&papers) || papers.iter().all(|paper| paper.why.is_none()) {
                context.fresh();
            } else {
                publish(context, &papers, false);
            }
        }
        let is_seen = context.wanted("news.*");
        for paper in &mut papers {
            if out.len() >= AT_ONCE {
                break;
            }
            let is_time = paper.by_person || (is_seen && paper.due <= Instant::now());
            if paper.is_out || !is_time {
                continue;
            }
            let by_person = std::mem::take(&mut paper.by_person);
            paper.is_out = true;
            let (net, address) = (net.clone(), paper.address.clone());
            let (id, saves) = (paper.id.clone(), paper.saves);
            // Without the feed itself, what the server says of the last one is of no use.
            let known = paper.known.clone().filter(|_| paper.feed.is_some());
            out.push(async move {
                let fetched = fetch(&net, address.clone(), known, by_person).await;
                (id, saves, address, fetched)
            });
        }
    }
}
