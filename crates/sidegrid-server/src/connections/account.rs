//! The sign-in to Themely. It is no connection: no source gets it, and no list has it. It lies sealed beside the connections' keys, and opens
//! for Themely's own host alone. What the shop does with it is in `market/account.rs`.
use super::sealed::{For, Sealed};
use super::tokens::Busy;
use super::{Saved, lock};
use crate::store::{Refused, SECRETS};
use sidegrid_sources::Secret;

/// No connection is called that: their names have only letters, digits and dashes.
const OWN: For = For {
    belongs: "themely",
    connection: "@themely",
    origin: "https://themely.dev:443",
};
const FIELD: &str = "token";

impl Saved {
    /// What is kept of it. None: nothing, or it was sealed by another user or on another PC.
    pub fn account(&self) -> Result<Option<Secret>, Refused> {
        let _files = lock(&self.files);
        Ok(Sealed::read(&self.store)?.open(OWN, FIELD))
    }

    /// Keeps this in the place of what there was. None: it goes, also out of the files that were put aside and can have it too.
    pub fn keep_account(&self, new: Option<&Secret>) -> Result<(), Refused> {
        let mut read = lock(&self.files);
        let mut keys = self.keys()?;
        if let Some(new) = new {
            keys.new.put(OWN, FIELD, new)?;
        } else {
            self.store.drop_aside(SECRETS)?;
            keys.new.drop(OWN.connection, &[FIELD]);
        }
        *read = None;
        keys.new.write(&self.store)?;
        self.signed.written();
        Ok(())
    }

    /// While this is there, a stop waits: something is on its way that comes only once.
    pub fn busy(&self) -> Busy {
        self.signed.busy()
    }
}
