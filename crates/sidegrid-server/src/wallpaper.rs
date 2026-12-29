//! Sets Windows' wallpaper to a picture of the library, for a scene that the user made. What was there can always come back, or nothing is
//! changed. The switch in Settings › Safety is looked at before anything here is asked.
use crate::store::{Store, disk};
use crate::values::Values;
use serde_json::Value;
use sidegrid_sources::Host;
use sidegrid_sources::wallpaper::{Behind, Desktop, FILL, Found, Windows};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

/// In the folder of the server's own files: Windows and what goes back need the files as long as they are used.
const FOLDER: &str = "state/wallpaper";

/// In the place of Windows, where nothing of it may be touched.
struct Nothing;

impl Desktop for Nothing {
    fn find(&self) -> Result<Found, String> {
        Err("This copy of Sidegrid is only for trying out, so it leaves Windows alone.".into())
    }

    fn put(&self, _: &Behind) -> Result<(), String> {
        self.find().map(drop)
    }
}

/// Windows itself is only for the app of the user: never for a debug build, nor for one with a data folder of its own, as tests have.
fn desktop(is_debug: bool, has_folder: bool) -> Box<dyn Desktop> {
    match is_debug || has_folder {
        true => Box::new(Nothing),
        false => Box::new(Windows),
    }
}

pub struct Wallpaper {
    store: Arc<Store>,
    desktop: Box<dyn Desktop>,
    /// Held while one is changed.
    one: Mutex<()>,
}

/// Whether the user lets scenes change it.
pub fn is_on(values: &Values) -> bool {
    values.setting("safety.desktop") == Some(Value::Bool(true))
}

impl Wallpaper {
    pub fn new(store: Arc<Store>) -> Self {
        let has_folder = std::env::var_os("SIDEGRID_DATA_DIR").is_some();
        Self::on(store, desktop(cfg!(debug_assertions), has_folder))
    }

    pub fn on(store: Arc<Store>, desktop: Box<dyn Desktop>) -> Self {
        Self {
            store,
            desktop,
            one: Mutex::default(),
        }
    }

    /// What is there now, or why it is left alone.
    pub fn now(&self) -> Result<Behind, String> {
        self.desktop.find()?.judged(Path::is_file)
    }

    /// The same with this picture of the library on every monitor. Its file is there after this. `kept`: the files that something can go
    /// back to.
    pub fn with(&self, now: &Behind, picture: &str, kept: &[PathBuf]) -> Result<Behind, String> {
        let _one = self.one.lock().unwrap_or_else(PoisonError::into_inner);
        let name = picture.strip_prefix("mine/").unwrap_or_default();
        let made = self.store.for_windows(name).map_err(|_| {
            "This picture isn't in your library any more, or can't be a wallpaper.".to_string()
        })?;
        let folder = self.store.root().join(FOLDER);
        let file = folder.join(format!("{}.{}", disk::version(&made.1), made.0));
        if !file.is_file() {
            let written = disk::write(self.store.root(), &file, &made.1);
            written.map_err(|_| "Can't write the wallpaper to the data folder.".to_string())?;
        }
        let used = now.pictures.iter().map(|(_, picture)| picture);
        let used: Vec<_> = used.chain(kept).chain([&file]).collect();
        for old in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if !used.contains(&&old.path()) {
                let _ = std::fs::remove_file(old.path());
            }
        }
        let pictures = now.pictures.iter();
        Ok(Behind {
            pictures: pictures.map(|(on, _)| (on.clone(), file.clone())).collect(),
            position: FILL,
        })
    }

    /// Has Windows show this, and looks whether it does.
    pub fn put(&self, behind: &Behind) -> Result<(), String> {
        self.desktop.put(behind)?;
        let now = self.desktop.find()?;
        let is_so = now.pictures.iter().all(|one| {
            let mut all = behind.pictures.iter();
            all.find(|own| own.0 == one.0).is_none_or(|own| own == one)
        });
        is_so
            .then_some(())
            .ok_or_else(|| "Windows didn't take the wallpaper.".to_string())
    }
}

#[cfg(test)]
pub mod stand_in {
    use super::*;

    /// A desktop that is only here.
    #[derive(Clone, Default)]
    pub struct Made(pub Arc<Mutex<Found>>);

    impl Desktop for Made {
        fn find(&self) -> Result<Found, String> {
            Ok(self.0.lock().expect("the desktop").clone())
        }

        fn put(&self, behind: &Behind) -> Result<(), String> {
            let mut now = self.0.lock().expect("the desktop");
            now.pictures.clone_from(&behind.pictures);
            now.position = behind.position;
            Ok(())
        }
    }
}

#[test]
fn only_the_app_of_the_user_reaches_windows() {
    for (is_debug, has_folder) in [(true, false), (false, true), (true, true)] {
        assert!(desktop(is_debug, has_folder).find().is_err());
    }
}
