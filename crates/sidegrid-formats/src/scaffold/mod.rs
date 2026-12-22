//! `sidegrid new`: a folder for a package of one kind that already passes the check, with what the person writing it needs.
mod templates;

use crate::finding::Sink;
use crate::package::check_id;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// What kind of package to start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Plugin,
    Widget,
    Theme,
    Screen,
}

impl Kind {
    /// From the word typed on the command line.
    pub fn named(word: &str) -> Option<Self> {
        match word {
            "plugin" => Some(Self::Plugin),
            "widget" => Some(Self::Widget),
            "theme" => Some(Self::Theme),
            "screen" => Some(Self::Screen),
            _ => None,
        }
    }
}

/// Makes the folder `<id>` in `parent`. Never touches a folder that is already there. Gives its path.
pub fn create(kind: Kind, id: &str, parent: &Path) -> Result<PathBuf, String> {
    let mut sink = Sink::new(".");
    check_id(id, &mut sink);
    if let Some(first) = sink.findings.first() {
        return Err(first.problem.clone());
    }
    let folder = parent.join(id);
    fs::create_dir(&folder).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("{} is already there", folder.display()),
        _ => format!("cannot make {}: {e}", folder.display()),
    })?;
    let written = templates::files(kind, id)
        .into_iter()
        .try_for_each(|(path, text)| write(&folder, &path, &text));
    if let Err(why) = written {
        // Nothing half made is left behind: the folder was made here, a moment ago.
        let _ = fs::remove_dir_all(&folder);
        return Err(why);
    }
    Ok(folder)
}

/// What lies beside one of the user's own themes for whoever writes it with an agent. `id` is its folder's name.
pub fn guide_for_own_theme(id: &str) -> String {
    let guide = templates::guide(Kind::Theme);
    format!(
        "# This folder is one theme\n\n\
         Sidegrid wrote this file, and writes it again whenever the user asks for it. Notes of your own belong elsewhere.\n\n\
         - The theme is `theme.json` here. `fonts/`, `images/`, `icons/`, `drawings/` and `effects/` lie beside it. Change nothing outside this folder.\n\
         - It is one of the user's own, and not a package: there is nothing to make with `sidegrid new`, and where the guide says `themes/<name>/`, it is this folder.\n\
         - Sidegrid shows it under Theme, Yours, and draws it again each time a file is saved. Save only files that are whole.\n\
         - If the command `sidegrid` is there, run it in this folder: `sidegrid check ../..` and `sidegrid picture ../.. --only {id} --out <a folder outside of here>`.\n\n\
         {guide}"
    )
}

fn write(folder: &Path, path: &str, text: &str) -> Result<(), String> {
    let target = folder.join(path);
    let wrong = |e: std::io::Error| format!("cannot write {}: {e}", target.display());
    if let Some(dir) = target.parent() {
        fs::create_dir_all(dir).map_err(wrong)?;
    }
    File::create_new(&target)
        .and_then(|mut f| f.write_all(text.as_bytes()))
        .map_err(wrong)
}
