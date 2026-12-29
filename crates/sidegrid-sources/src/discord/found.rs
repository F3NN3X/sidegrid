//! The channels of all the user's servers, for who chooses some of them, and what is missing there.
use serde_json::{Value, json};
use std::collections::HashSet;

/// So many can be chosen from.
pub const MOST_LISTED: usize = 2000;

/// The channels there are to choose from.
#[derive(Default)]
pub struct Found {
    pub rows: Vec<Value>,
    ids: HashSet<String>,
    /// How many servers didn't say which they have.
    pub silent: usize,
    /// Discord didn't say which servers there are.
    pub is_silent: bool,
    is_cut: bool,
}

impl Found {
    pub fn put(&mut self, id: &str, name: &str) {
        if self.ids.contains(id) {
            return;
        }
        if self.rows.len() == MOST_LISTED {
            self.is_cut = true;
            return;
        }
        self.ids.insert(id.to_string());
        self.rows.push(json!({ "id": id, "name": name }));
    }

    /// What isn't in it, and why.
    pub fn lacks(&self) -> Option<String> {
        let again = "Close this and open it again to ask once more.";
        let silent = match (self.is_silent, self.silent) {
            (true, _) => format!("Discord didn't say which servers you are on. {again}"),
            (_, 0) => String::new(),
            (_, 1) => {
                format!("One of your servers didn't answer, so its channels are missing. {again}")
            }
            (_, many) => format!(
                "{many} of your servers didn't answer, so their channels are missing. {again}"
            ),
        };
        let cut = match self.is_cut {
            true => format!("Only the first {MOST_LISTED} channels are here."),
            false => String::new(),
        };
        let say = format!("{silent} {cut}").trim().to_string();
        Some(say).filter(|say| !say.is_empty())
    }
}
