//! What of a plugin's is passed on to a page: a picture, or a stream that goes on for as long as its connection does.
use super::Plugins;
use super::door::No;
use super::one::{One, lock};
use super::pictures::Media;
use sidegrid_sources::asking::Wanted;
use std::sync::Arc;

/// Whose it is.
pub struct Of {
    one: Arc<One>,
    key: String,
}

impl Of {
    pub fn connection(&self) -> &str {
        self.one.id()
    }

    /// Waits until the connection is read no more, or is another one.
    pub async fn ends(&self) {
        self.one.ends().await;
    }

    /// Whether a value names it now that whoever has it `may` see.
    pub fn is_for(&self, may: impl Fn(&str) -> bool) -> bool {
        self.one.links.has(&self.key, may)
    }
}

impl Plugins {
    /// Whether there is one that a value names which whoever asks `may` see.
    pub fn has_picture(&self, key: &str, may: impl Fn(&str) -> bool) -> bool {
        let running = lock(&self.running);
        let mut all = running.values().map(|own| &own.one);
        all.any(|one| !one.is_over() && one.links.has(key, &may))
    }

    /// A picture or a stream that a value names, when whoever asks `may` see that value. None: there is none.
    pub async fn picture(
        &self,
        key: &str,
        wanted: Option<Wanted>,
        may: impl Fn(&str) -> bool,
    ) -> Option<Result<(Media, Of), String>> {
        let one = {
            let running = lock(&self.running);
            let mut all = running.values().map(|own| &own.one);
            let one = all.find(|one| !one.is_over() && one.links.has(key, &may));
            Arc::clone(one?)
        };
        let fetched = tokio::select! {
            () = one.ends() => Err(No::Over),
            fetched = one.links.fetch(key, wanted, &one.door, &one.waits) => fetched,
        };
        let key = key.to_string();
        Some(match fetched {
            Ok(media) => Ok((media, Of { one, key })),
            Err(no) => Err(no.plain()),
        })
    }
}
