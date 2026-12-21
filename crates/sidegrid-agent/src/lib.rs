// Unsafe code is allowed only in the small `win.rs` modules, which give the rest of the crate a safe face.
#![deny(unsafe_code)]
//! What the program that a coding agent starts and the server say to each other, and how each knows that it is the other.
//!
//! The program never fails an agent and never holds it up: every error is swallowed, it ends with 0, and it gives up on a server that
//! doesn't answer. What the agent tells it is cut down to a few words and numbers before it leaves the program. Only a request that a
//! person may answer on a display is told as a whole, and the server has to say first that it wants it.
pub mod ask;
pub mod event;
pub mod home;
mod http;
mod input;
pub mod key;
pub mod numbers;
mod plain;
pub mod run;
pub mod shell;
pub mod signed;
#[cfg(windows)]
pub mod win;
pub mod wrap;

pub use http::PROOF;
pub use plain::plain;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Claude,
    Codex,
}

impl Agent {
    pub const ALL: [Agent; 2] = [Agent::Claude, Agent::Codex];

    /// As it is written in a command, and in the names of its values.
    pub fn id(self) -> &'static str {
        match self {
            Agent::Claude => "claude",
            Agent::Codex => "codex",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Agent::Claude => "Claude Code",
            Agent::Codex => "Codex",
        }
    }

    pub fn of(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.id() == id)
    }
}

/// What the program tells the server. This is all of it: a field that isn't here can't get out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Said {
    Event(event::Event),
    Numbers(numbers::Numbers),
}
