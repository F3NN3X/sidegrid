//! Which games run now: those with a process whose file is in the folder of the game.
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Default)]
pub struct Running {
    /// Where the file of each process is, by its number and when it began: it is asked for once.
    files: HashMap<(u32, u64), Option<String>>,
}

/// As two ways to the same place are the same.
fn plain(path: &Path) -> String {
    let path = path.to_string_lossy().replace('/', "\\").to_lowercase();
    let path = path.strip_prefix("\\\\?\\").unwrap_or(&path);
    path.trim_end_matches('\\').to_string()
}

/// The ids of those that one of these files is of.
pub fn those<'a>(
    folders: impl Iterator<Item = (&'a str, &'a Path)>,
    files: &HashSet<String>,
) -> HashSet<String> {
    let is_in = |folder: &str, file: &String| {
        let rest = file.strip_prefix(folder);
        rest.is_some_and(|rest| rest.starts_with('\\'))
    };
    folders
        .filter_map(|(id, folder)| {
            // Said by a file of its shop, and looked at here: so never when another PC would have to answer.
            let folder = &super::here(folder.to_str()?)?;
            let mut own = vec![plain(folder)];
            // Windows can have a package in one place, and show it in another.
            own.extend(folder.canonicalize().ok().map(|path| plain(&path)));
            // A folder that is a whole drive, or nothing, would be every program's.
            own.retain(|folder| folder.matches('\\').count() >= 2);
            let runs = own
                .iter()
                .any(|own| files.iter().any(|file| is_in(own, file)));
            runs.then(|| id.to_string())
        })
        .collect()
}

impl Running {
    #[cfg(windows)]
    pub fn of<'a>(
        &mut self,
        folders: impl Iterator<Item = (&'a str, &'a Path)>,
    ) -> HashSet<String> {
        use crate::win::{names, system};
        let all = system::processes().unwrap_or_default();
        let had = std::mem::take(&mut self.files);
        for process in &all {
            let key = (process.pid, process.create);
            let file = had.get(&key).cloned();
            let file = file
                .unwrap_or_else(|| names::path_of(process.pid).map(|path| plain(Path::new(&path))));
            self.files.insert(key, file);
        }
        those(folders, &self.files.values().flatten().cloned().collect())
    }

    #[cfg(not(windows))]
    pub fn of<'a>(
        &mut self,
        folders: impl Iterator<Item = (&'a str, &'a Path)>,
    ) -> HashSet<String> {
        those(folders, &self.files.values().flatten().cloned().collect())
    }
}
