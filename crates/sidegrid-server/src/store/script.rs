//! The script beside one of the user's own widgets: read and changed as the document is, from the version it was made from. The one
//! before stays in `state/replaced/`, with those of its widget.
use super::{Doc, Kind, MadeFrom, Read, Refused, Saved, Store, disk, lock, replaced};
use serde_json::{Value, json};
use sidegrid_formats::LARGEST_SCRIPT;
use std::path::PathBuf;

const SCRIPT: &str = "view.js";

impl Store {
    fn script_file(&self, widget: &Doc) -> Result<PathBuf, Refused> {
        if widget.kind != Kind::Widgets {
            return Err(Refused::Missing);
        }
        Ok(widget.whole(&self.root).join(SCRIPT))
    }

    /// As `{ "text": "…" }`.
    pub fn script(&self, widget: &Doc) -> Result<Read, Refused> {
        let _inside = self.enter();
        let restored = self.restored();
        let file = self.script_file(widget)?;
        let bytes = disk::read(&self.root, &file).map_err(|e| disk::refused(&e))?;
        let bytes = bytes.ok_or(Refused::Missing)?;
        let version = disk::version(&bytes);
        let text = String::from_utf8(bytes)
            .map_err(|_| Refused::Broken("view.js is not text in UTF-8".into(), version.clone()))?;
        Ok(Read {
            json: json!({ "text": text }).to_string().into_bytes(),
            version: Some(version),
            restored,
        })
    }

    /// Writes one that is there already. `knows`: as `write_knowing`.
    pub fn write_script(
        &self,
        widget: &Doc,
        json: &[u8],
        from: &MadeFrom,
        knows: Option<&str>,
    ) -> Result<Saved, Refused> {
        let _inside = self.enter_to_change()?;
        let file = self.script_file(widget)?;
        let new: Value = super::parsed(json)?;
        let text = new.get("text").and_then(Value::as_str);
        let text = text.ok_or_else(|| Refused::Unusable("there is no text in it".into()))?;
        if text.len() as u64 > LARGEST_SCRIPT {
            let most = LARGEST_SCRIPT / 1024;
            let why = format!("view.js exceeds the {most} KB limit and won't load");
            return Err(Refused::Unusable(why));
        }
        let own = self.own(widget);
        let _own = lock(&own);
        let of = self.bytes(widget)?.ok_or(Refused::Missing)?;
        let old = disk::read(&self.root, &file).map_err(|e| disk::refused(&e))?;
        let now = old.as_deref().map(disk::version);
        let (Some(old), MadeFrom::Version(from)) = (old, from) else {
            return Err(Refused::Stale(now));
        };
        if now.as_ref() != Some(from) || self.is_before(knows) {
            return Err(Refused::Stale(now));
        }
        if old != text.as_bytes() {
            self.change(|| {
                replaced::keep_script(&self.root, widget, &old)
                    .and_then(|()| disk::write(&self.root, &file, text.as_bytes()))
                    .map_err(|e| disk::refused(&e))
            })?;
            self.watch
                .saved_whole(&self.root, widget, &disk::version(&of));
        }
        Ok(Saved {
            version: disk::version(text.as_bytes()),
            findings: Vec::new(),
            copy: None,
            renamed: None,
        })
    }
}
