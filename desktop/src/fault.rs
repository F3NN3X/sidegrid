//! What keeps Sidegrid from being there, in words that the tray, the open windows and the rescue page share.
use serde::Serialize;
use std::path::Path;

/// What it is, as far as something else helps with each.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Somebody else has the port, or Windows keeps it.
    Port,
    /// The server's program can't be started.
    Missing,
    /// The data folder can't be used.
    Folder,
    /// The server ends as soon as it starts, or again and again.
    Ends,
    /// The web engine ended again and again under a window of ours.
    Window,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Fault {
    pub kind: Kind,
    /// A sentence, or more, without a capital at the start: something can stand before it.
    pub say: String,
}

impl Fault {
    pub fn new(kind: Kind, say: impl Into<String>) -> Self {
        let say = say.into();
        Self { kind, say }
    }

    /// The server ended before it was ready: with this code, and this as the last it said.
    pub fn ended(root: &Path, code: u32, said: String) -> Self {
        let kind = if code == u32::from(sidegrid_server::serve::PORT_TAKEN) {
            Kind::Port
        } else if std::fs::read_dir(root).is_err() {
            Kind::Folder
        } else {
            Kind::Ends
        };
        if said.is_empty() {
            Self::new(kind, "the server ended before it was ready.")
        } else {
            Self::new(kind, said)
        }
    }
}
