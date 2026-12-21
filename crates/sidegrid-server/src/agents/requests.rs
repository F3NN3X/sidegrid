//! What agents ask now, for as long as somebody can answer it. It is only held here: never written down, and gone when it is over.
//! Silence is no answer, whatever it comes from.
use crate::clock;
use crate::store::disk;
use serde_json::{Value, json};
use sidegrid_agent::ask::Request;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

/// How long a person has. The program that asks gives up later, and the agent later than that.
const WAIT: Duration = Duration::from_secs(25);
/// How often it is looked whether there still is a display to answer it on.
const LOOK: Duration = Duration::from_secs(1);
/// How long there can be none. A page that loads anew, or lost its connection, is back within that.
const AWAY: Duration = Duration::from_secs(3);
/// So many at a time. More than that nobody reads.
const MOST: usize = 8;

/// What became of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    Allowed(String),
    Denied(String),
    /// Nobody answered in time.
    Silent,
    /// The agent doesn't wait any more.
    Gone,
}

pub struct Asked {
    pub id: String,
    pub request: Request,
    /// When it was asked, in ms.
    pub at: u64,
    until: Instant,
    answer: Mutex<Option<oneshot::Sender<End>>>,
}

impl Asked {
    /// As `WireLiveAsk`, but for how long there is left, which is another number each time.
    pub fn shown(&self) -> Value {
        let mut shown = json!({
            "id": self.id, "agent": self.request.agent.title(),
            "tool": self.request.tool, "fields": self.request.fields,
        });
        if let Some(project) = &self.request.project {
            shown["project"] = project.clone().into();
        }
        shown
    }

    pub fn left(&self) -> u64 {
        let left = self.until.saturating_duration_since(Instant::now());
        left.as_millis() as u64
    }
}

pub type All = Arc<Vec<Arc<Asked>>>;

pub struct Requests(watch::Sender<All>);

impl Default for Requests {
    fn default() -> Self {
        Self(watch::Sender::new(All::default()))
    }
}

/// Why something can't be answered.
#[derive(Debug, PartialEq, Eq)]
pub struct Over;

impl Requests {
    pub fn hear(&self) -> watch::Receiver<All> {
        self.0.subscribe()
    }

    /// None when there are too many already. What comes back waits for the answer, and as long as it is there the request is shown.
    pub fn ask(self: &Arc<Self>, request: Request) -> Option<Waiting> {
        let mut id = [0; 16];
        getrandom::fill(&mut id).ok()?;
        let (answer, answered) = oneshot::channel();
        let asked = Arc::new(Asked {
            id: disk::hex(&id),
            request,
            at: clock::millis(),
            until: Instant::now() + WAIT,
            answer: Mutex::new(Some(answer)),
        });
        let is_in = self.0.send_if_modified(|all| {
            let has_room = all.len() < MOST;
            if has_room {
                Arc::make_mut(all).push(Arc::clone(&asked));
            }
            has_room
        });
        is_in.then(|| Waiting {
            requests: Arc::clone(self),
            asked,
            answered,
        })
    }

    /// The first answer counts. A later one is told that it is over.
    pub fn answer(&self, id: &str, end: End) -> Result<(), Over> {
        let asked = self.0.borrow().iter().find(|a| a.id == id).cloned();
        let asked = asked.ok_or(Over)?;
        let answer = asked
            .answer
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        answer.ok_or(Over)?.send(end).map_err(|_| Over)
    }
}

pub struct Waiting {
    requests: Arc<Requests>,
    pub asked: Arc<Asked>,
    answered: oneshot::Receiver<End>,
}

impl Waiting {
    /// Waits for the answer, as long as `is_shown` says that there is somebody to give one, or that was so a moment ago.
    pub async fn end(&mut self, is_shown: impl Fn() -> bool) -> End {
        let shown = async {
            let mut last = Instant::now();
            while last.elapsed() < AWAY {
                if is_shown() {
                    last = Instant::now();
                }
                tokio::time::sleep(LOOK).await;
            }
        };
        tokio::select! {
            biased;
            end = &mut self.answered => end.unwrap_or(End::Silent),
            () = tokio::time::sleep_until(self.asked.until) => End::Silent,
            () = shown => End::Silent,
        }
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.requests.0.send_modify(|all| {
            Arc::make_mut(all).retain(|a| a.id != self.asked.id);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sidegrid_agent::Agent;

    fn request() -> Request {
        Request {
            agent: Agent::Claude,
            session: "a".into(),
            project: None,
            tool: "Bash".into(),
            fields: Vec::new(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn silence_is_no_answer() {
        let all = Arc::new(Requests::default());
        let began = Instant::now();
        let mut waiting = all.ask(request()).expect("room");
        assert_eq!(waiting.end(|| true).await, End::Silent);
        assert_eq!(began.elapsed(), WAIT);
        let id = waiting.asked.id.clone();
        drop(waiting);
        let late = all.answer(&id, End::Allowed("desk".into()));
        assert_eq!(late, Err(Over));
        let mut nobody = all.ask(request()).expect("room");
        assert_eq!(nobody.end(|| false).await, End::Silent);
        assert_eq!(began.elapsed(), WAIT + AWAY, "nobody is waited for");
        let mut back = all.ask(request()).expect("room");
        let began = Instant::now();
        let is_back = || began.elapsed() > LOOK;
        let answered = async {
            tokio::time::sleep(AWAY * 2).await;
            let _ = all.answer(&all.0.borrow()[1].id.clone(), End::Denied("desk".into()));
        };
        let (end, ()) = tokio::join!(back.end(is_back), answered);
        assert_eq!(end, End::Denied("desk".into()), "a page that came back");
    }

    #[tokio::test]
    async fn the_first_answer_counts_and_there_is_an_end_to_them() {
        let all = Arc::new(Requests::default());
        let mut waiting: Vec<_> = (0..MOST).map_while(|_| all.ask(request())).collect();
        assert_eq!(waiting.len(), MOST);
        assert!(all.ask(request()).is_none());
        let id = waiting[0].asked.id.clone();
        let denied = End::Denied("desk".into());
        assert_eq!(all.answer(&id, denied.clone()), Ok(()));
        assert_eq!(all.answer(&id, End::Allowed("desk".into())), Err(Over));
        assert_eq!(waiting[0].end(|| true).await, denied);
        drop(waiting);
        assert!(all.hear().borrow().is_empty());
    }
}
