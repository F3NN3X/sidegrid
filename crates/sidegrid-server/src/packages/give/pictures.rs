//! The pictures and videos that go with something: under other names, and without what a camera wrote in them.
use super::choose::Choices;
use super::{Line, Making};
use crate::store::{Kind, Refused, bare};
use sidegrid_formats::LARGEST_IN_PACKAGE;
use std::collections::{BTreeMap, BTreeSet};

/// So much of them goes in all, in bytes: with more the file is larger than any package can be.
const MOST: usize = 56 * 1024 * 1024;

/// Those of one document, as they are found in it.
pub struct Pictures<'a> {
    making: &'a Making<'a>,
    /// Which document of the user's names them.
    of: (Kind, &'a str),
    /// Its folder in the package.
    folder: String,
    /// How much there is of others already.
    had: usize,
    /// Where they are, when that isn't the screen.
    pub at: String,
    known: BTreeMap<String, Option<String>>,
    /// By their places in the package.
    pub files: BTreeMap<String, Vec<u8>>,
    pub left: Vec<Line>,
    /// Those that the user can say yes to.
    pub choices: Choices,
    /// Who made those that somebody else did.
    pub credits: BTreeSet<String>,
}

impl<'a> Pictures<'a> {
    pub fn new(making: &'a Making<'a>, of: (Kind, &'a str), folder: &str, had: usize) -> Self {
        Self {
            making,
            of,
            folder: folder.to_string(),
            had,
            at: String::new(),
            known: BTreeMap::new(),
            files: BTreeMap::new(),
            left: Vec::new(),
            choices: Choices::default(),
            credits: BTreeSet::new(),
        }
    }

    fn bytes(&self, name: &str) -> Result<(&'static str, Vec<u8>), String> {
        let own = name.strip_prefix("mine/");
        if own.is_some() && !self.of.1.starts_with("mine/") {
            let why =
                "It is one of yours, and what names it is from a shared file of somebody else.";
            return Err(why.into());
        }
        let bytes = match own {
            Some(own) => self.making.store.of_library(own),
            None => self.making.beside(self.of, name),
        };
        let bytes = bytes.map_err(|why| match why {
            Refused::Unusable(why) => why,
            _ => "It isn't there any more, or it can't be read.".to_string(),
        })?;
        let (ending, bytes) = bare(&bytes)?;
        if bytes.len() as u64 > LARGEST_IN_PACKAGE {
            return Err("Exceeds the 20 MB limit per package file.".into());
        }
        let all: usize = self.files.values().map(Vec::len).sum();
        if self.had + all + bytes.len() > MOST {
            return Err("Would exceed the package size limit.".into());
        }
        Ok((ending, bytes))
    }

    /// Takes this one in, and gives its new name. None: it doesn't go, which is said.
    pub fn take(&mut self, name: &str) -> Option<String> {
        if let Some(known) = self.known.get(name) {
            return known.clone();
        }
        let new = match self.bytes(name) {
            Ok((ending, bytes)) => {
                // What it was called can say more than anybody wants to give.
                let new = format!("files/picture-{}.{ending}", self.files.len() + 1);
                let goes = match &self.making.wanted.chosen {
                    None => true,
                    Some(chosen) => {
                        let by = self
                            .choices
                            .picture(chosen, self.of, name, (&new, &self.at));
                        let credit = |by: &&str| !by.trim().is_empty();
                        let credit = by.filter(credit).map(|by| format!("{new}: {}", by.trim()));
                        self.credits.extend(credit);
                        by.is_some()
                    }
                };
                goes.then(|| {
                    self.files.insert(format!("{}/{new}", self.folder), bytes);
                    new
                })
            }
            Err(why) => {
                let own = name.rsplit('/').next().unwrap_or_default();
                let ending = own.rsplit('.').next().unwrap_or_default().to_lowercase();
                let what = match ending.as_str() {
                    "mp4" | "webm" => "video",
                    _ => "picture",
                };
                self.left.push(Line(format!("The {what} {own}"), Some(why)));
                None
            }
        };
        self.known.insert(name.to_string(), new.clone());
        new
    }
}
