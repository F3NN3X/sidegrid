//! The picture behind the windows of Windows. Something is changed only when what is there now can come back: one picture for each monitor,
//! and nothing that changes them by itself.
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The picture of each monitor that is on, by the name Windows has for it, and how they lie there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Behind {
    pub pictures: Vec<(String, PathBuf)>,
    /// As Windows counts it.
    pub position: i32,
}

/// Fills the monitor, and cuts off what is left over.
pub const FILL: i32 = 4;

/// All that Windows says of it.
#[derive(Debug, Clone, Default)]
pub struct Found {
    pub pictures: Vec<(String, PathBuf)>,
    pub position: i32,
    pub is_slideshow: bool,
    /// What the user chose in Windows' settings: 0 is a picture. None: Windows doesn't say.
    pub kind: Option<u32>,
    pub is_forbidden: bool,
    /// The names of the programs that run.
    pub programs: Vec<String>,
}

/// The programs that draw one themselves, by the beginning of their file names. One that isn't here isn't seen.
const DRAWS: [(&str, &str); 4] = [
    ("wallpaper32.", "Wallpaper Engine"),
    ("wallpaper64.", "Wallpaper Engine"),
    ("lively.", "Lively Wallpaper"),
    ("livelywpf.", "Lively Wallpaper"),
];

impl Found {
    /// Whether the pictures are the user's to choose one by one, and nothing changes them by itself. Else what does.
    pub fn free(&self) -> Result<(), String> {
        let no = |why: &str| Err(why.to_string());
        if self.is_forbidden {
            return no("Your organization has set the wallpaper of this PC.");
        }
        let draws = self.programs.iter().find_map(|name| {
            let name = name.to_lowercase();
            DRAWS.iter().find(|(front, _)| name.starts_with(front))
        });
        if let Some((_, name)) = draws {
            return Err(format!(
                "{name} is running and draws the wallpaper. Close it first."
            ));
        }
        if self.is_slideshow || self.kind == Some(2) {
            return no("A slideshow is on in Windows. Choose a picture there first.");
        }
        // Where Windows keeps those of Spotlight. Not every version says the kind.
        let is_spotlight = |(_, picture): &(String, PathBuf)| {
            let mut folders = picture.components();
            folders.any(|own| own.as_os_str().eq_ignore_ascii_case("IrisService"))
        };
        if self.kind == Some(3) || self.pictures.iter().any(is_spotlight) {
            return no("Windows Spotlight is on. Choose a picture in Windows first.");
        }
        Ok(())
    }

    /// What is there, when it can come back. Else why nothing is changed.
    pub fn judged(self, is_file: impl Fn(&Path) -> bool) -> Result<Behind, String> {
        let no = |why: &str| Err(why.to_string());
        self.free()?;
        let is_none = |(_, picture): &(String, PathBuf)| picture.as_os_str().is_empty();
        if self.kind == Some(1) || self.pictures.is_empty() || self.pictures.iter().any(is_none) {
            return no("Windows shows a plain color. Choose a picture there first.");
        }
        if !self.pictures.iter().all(|(_, picture)| is_file(picture)) {
            return no(
                "The file of the wallpaper on one of your monitors is gone, so it couldn't come back. Choose a picture for that monitor in Windows.",
            );
        }
        Ok(Behind {
            pictures: self.pictures,
            position: self.position,
        })
    }
}

/// Why it wasn't done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    /// Windows hasn't answered in time. It can still do it later.
    Late,
    No,
}

impl Fail {
    pub fn say(self) -> &'static str {
        match self {
            Self::Late => "Windows doesn't answer now. Try again in a moment.",
            Self::No => "Windows didn't take the wallpaper.",
        }
    }
}

/// Windows, or what stands in for it.
pub trait Desktop: Send + Sync {
    /// Looks, and changes nothing.
    fn find(&self) -> Result<Found, String>;
    /// Gives these monitors these pictures, one after the other, and then has all lie like this. No other monitor gets another one. When it
    /// fails, some of it can be done.
    fn put(&self, pictures: &[(String, PathBuf)], position: Option<i32>) -> Result<(), Fail>;
}

/// The real one.
#[cfg(windows)]
pub struct Windows;

#[cfg(windows)]
impl Desktop for Windows {
    fn find(&self) -> Result<Found, String> {
        crate::win::wallpaper::find()
    }

    fn put(&self, pictures: &[(String, PathBuf)], position: Option<i32>) -> Result<(), Fail> {
        crate::win::wallpaper::put(pictures, position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found() -> Found {
        Found {
            pictures: vec![
                ("one".into(), "a.jpg".into()),
                ("two".into(), "b.jpg".into()),
            ],
            kind: Some(0),
            programs: vec!["explorer.exe".into()],
            ..Found::default()
        }
    }

    #[test]
    fn only_what_can_come_back_is_changed() {
        let judged = |found: Found| found.judged(|file| file != Path::new("gone.jpg"));
        assert_eq!(judged(found()).expect("a picture").pictures.len(), 2);
        let not = |change: &dyn Fn(&mut Found), why: &str| {
            let mut found = found();
            change(&mut found);
            let said = judged(found).expect_err(why);
            assert!(said.contains(why), "{said}");
        };
        not(&|f| f.is_forbidden = true, "organization");
        not(
            &|f| f.programs.push("Wallpaper64.exe".into()),
            "Wallpaper Engine",
        );
        not(&|f| f.is_slideshow = true, "slideshow");
        not(&|f| f.kind = Some(2), "slideshow");
        not(&|f| f.kind = Some(3), "Spotlight");
        not(
            &|f| (f.kind, f.pictures[0].1) = (None, "a/IrisService/b.jpg".into()),
            "Spotlight",
        );
        not(&|f| f.kind = Some(1), "plain color");
        not(&|f| f.pictures[1].1 = PathBuf::new(), "plain color");
        not(&|f| f.pictures[1].1 = "gone.jpg".into(), "gone");
        not(&|f| f.pictures.clear(), "plain color");
    }
}
