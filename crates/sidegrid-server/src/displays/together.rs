//! Which monitors were on at the same time, in `cache/`. One that was there beside another one isn't new when that is gone. The app sees
//! them all day, and the studio only while somebody looks. Without the file the studio asks once more at most.
use crate::log;
use crate::pc::monitors::Monitor;
use crate::store::disk;
use std::path::Path;

const FILE: &str = "cache/monitors.json";
/// The oldest go first.
const MOST: usize = 200;

type Pair = [String; 2];

#[derive(Default)]
pub struct Together(Vec<Pair>);

impl Together {
    pub fn read(root: &Path) -> Self {
        let bytes = disk::read(root, &root.join(FILE)).ok().flatten();
        let pairs = bytes.and_then(|bytes| serde_json::from_slice(&bytes).ok());
        Self(pairs.unwrap_or_default())
    }

    /// The paths of each two, in small letters.
    pub fn pairs(&self) -> &[Pair] {
        &self.0
    }

    /// These are on now. It is only written when two of them are new to each other.
    pub fn saw(&mut self, root: &Path, monitors: &[Monitor]) {
        let mut paths: Vec<_> = monitors.iter().map(|m| m.path.to_lowercase()).collect();
        paths.retain(|path| !path.is_empty());
        paths.sort();
        paths.dedup();
        let count = self.0.len();
        for (i, one) in paths.iter().enumerate() {
            for other in &paths[i + 1..] {
                let pair = [one.clone(), other.clone()];
                if !self.0.contains(&pair) {
                    self.0.push(pair);
                }
            }
        }
        if self.0.len() == count {
            return;
        }
        self.0.drain(..self.0.len().saturating_sub(MOST));
        let bytes = serde_json::to_vec(&self.0).unwrap_or_default();
        if let Err(why) = disk::write(root, &root.join(FILE), &bytes) {
            log::say(&format!("which monitors there are can't be kept: {why}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
}
