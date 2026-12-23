//! The user's folder, which the agents' own folders are in.
use crate::plain;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The folder that a test or a try gives, in the place of the user's own. Only a debug build looks at it.
pub const GIVEN: &str = "SIDEGRID_HOME";

/// The user's folder. A debug build only takes the one that is given, and one that is shipped only their own, or none when it runs with a
/// data folder that was given: neither a test nor a try ever comes near the agents that somebody works with. None: nothing is read and
/// nothing is written.
pub fn home() -> Option<PathBuf> {
    from(cfg!(debug_assertions), |name| std::env::var_os(name))
}

fn from(is_debug: bool, set: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| set(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = match (is_debug, set("SIDEGRID_DATA_DIR")) {
        (true, _) => set(GIVEN),
        (false, Some(_)) => None,
        (false, None) => set("USERPROFILE"),
    };
    home.filter(|home| home.is_absolute() && home.is_dir())
}

/// The name of the project a folder belongs to: its own, or that of the repository when it is a checkout an agent made for itself.
pub fn project(folder: &str) -> Option<String> {
    let whole = folder.replace('\\', "/");
    let folder = whole.split("/.claude/worktrees/").next()?;
    let name = Path::new(folder.trim_end_matches('/')).file_name()?;
    let name = name.to_str()?.trim();
    // A drive has none.
    (!name.is_empty() && !name.contains(':')).then(|| short(name))
}

/// A name as it is shown: with nothing in it that can't be seen, and never longer than this.
pub fn short(name: &str) -> String {
    plain(name).chars().take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_the_users_own_folder_in_a_test_or_a_try() {
        let real = std::env::temp_dir();
        let with = |names: &'static [&'static str]| {
            let real = real.clone();
            move |name: &str| names.contains(&name).then(|| real.clone().into_os_string())
        };
        assert_eq!(from(true, with(&["USERPROFILE"])), None, "a debug build");
        let tried = with(&["USERPROFILE", "SIDEGRID_DATA_DIR"]);
        assert_eq!(from(false, tried), None, "a data folder that was given");
        assert_eq!(from(false, with(&["USERPROFILE"])), Some(real.clone()));
        assert_eq!(from(true, with(&[GIVEN])), Some(real.clone()));
        assert_eq!(from(false, with(&[GIVEN])), None, "one that is shipped");
        if std::env::var_os(GIVEN).is_none() {
            assert_eq!(home(), None, "this very test");
        }
    }

    #[test]
    fn a_project_is_only_the_name_of_its_folder() {
        for (folder, name) in [
            (r"C:\Users\someone\code\garden", Some("garden")),
            ("/home/someone/garden/", Some("garden")),
            (r"D:\code\garden\.claude\worktrees\fix-1", Some("garden")),
            (
                "C:/code/gar\u{202e}den\ngood",
                Some("gar\\u{202e}den\u{23ce}good"),
            ),
            (r"D:\", None),
            ("", None),
        ] {
            assert_eq!(project(folder).as_deref(), name, "{folder}");
        }
    }
}
