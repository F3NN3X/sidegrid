//! Reading what the shops keep on this PC: never more of a file than it can be, and never a place that a file could lead to elsewhere.
use std::fs::{self, File, Metadata};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// The files of a folder that are looked at.
const MOST: usize = 5_000;

/// All of a text file, when it is no larger than this.
pub fn text(path: &Path, largest: u64) -> Option<String> {
    let mut bytes = Vec::new();
    let file = File::open(path).ok()?;
    file.take(largest + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= largest).then(|| String::from_utf8_lossy(&bytes).into_owned())
}

/// Those in a folder that `is` holds for, by their names in small letters, always in the same order.
pub fn inside(folder: &Path, is: impl Fn(&str) -> bool) -> Vec<(PathBuf, Metadata)> {
    let all = fs::read_dir(folder).into_iter().flatten().take(MOST);
    let mut all: Vec<_> = all
        .flatten()
        .filter(|entry| is(&entry.file_name().to_string_lossy().to_lowercase()))
        .filter_map(|entry| Some((entry.path(), entry.metadata().ok()?)))
        .collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    all
}

/// Another number when one of these is another file, or was written again. Nothing is opened.
pub fn stamp<'a>(all: impl IntoIterator<Item = (&'a Path, &'a Metadata)>) -> u64 {
    let mut hash = DefaultHasher::new();
    for (path, about) in all {
        (path, about.len(), about.modified().ok()).hash(&mut hash);
    }
    hash.finish()
}

/// A file inside a folder by the way a shop's own file says it. None when that leads out of it.
pub fn within(folder: &Path, way: &str) -> Option<PathBuf> {
    let way = Path::new(way.trim_start_matches(['\\', '/']));
    let is_plain = way
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    (is_plain && !way.as_os_str().is_empty() && !way.to_string_lossy().contains(':'))
        .then(|| folder.join(way))
}

/// The first of these that is a file.
pub fn first(all: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    all.into_iter().find(|path| path.is_file())
}
