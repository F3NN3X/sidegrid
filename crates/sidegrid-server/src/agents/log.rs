//! What was answered to an agent, on which display and for which tool. What was asked is never in it.
use super::requests::{Asked, End};
use crate::store::Store;
use serde_json::{Value, json};
use std::sync::{Mutex, PoisonError};

const NAME: &str = "agent-answers.json";
const MOST: usize = 200;

/// `state/agent-answers.json`, the newest first. None until it was read.
#[derive(Default)]
pub struct Answers(Mutex<Option<Vec<Value>>>);

impl Answers {
    fn with<T>(&self, store: &Store, work: impl FnOnce(&mut Vec<Value>) -> T) -> T {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let read = || {
            let bytes = store.own_file(NAME).ok().flatten();
            bytes.and_then(|b| serde_json::from_slice(&b).ok())
        };
        work(all.get_or_insert_with(|| read().unwrap_or_default()))
    }

    pub fn all(&self, store: &Store) -> Vec<Value> {
        self.with(store, |all| all.clone())
    }

    /// Writes on the disk, so it is never called from a task.
    pub fn add(&self, store: &Store, asked: &Asked, end: &End) {
        let (answer, display) = match end {
            End::Allowed(display) => ("allow", Some(display)),
            End::Denied(display) => ("deny", Some(display)),
            End::Silent => ("none", None),
            End::Gone => ("gone", None),
        };
        let request = &asked.request;
        let mut one = json!({
            "at": asked.at, "agent": request.agent, "tool": request.tool, "answer": answer,
        });
        if let Some(project) = &request.project {
            one["project"] = project.clone().into();
        }
        if let Some(display) = display {
            one["display"] = display.clone().into();
        }
        self.with(store, |all| {
            all.insert(0, one);
            all.truncate(MOST);
            let written = serde_json::to_vec_pretty(all).unwrap_or_default();
            // In a folder that can't be written to it is known until the server ends.
            let _ = store.write_own_file(NAME, &written);
        });
    }
}
