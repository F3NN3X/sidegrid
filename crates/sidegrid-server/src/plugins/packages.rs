//! Which packages have a plugin that can be used, and what is taken away when one is gone.
use super::Plugins;
use super::one::lock;
use crate::connections::kinds;
use crate::log;
use crate::store::disk;
use sha2::{Digest, Sha256};
use sidegrid_formats::installed::{self, Use};
use sidegrid_scripts::remove_container;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

/// What is known of the packages.
#[derive(Default)]
pub struct Packages {
    pub brought: kinds::Plugins,
    /// Those that have no plugin or can't be used, by what their folder had to be. They aren't looked at again until something changes.
    pub none: BTreeMap<String, String>,
    /// Those that are being changed now, so nothing of them begins.
    pub paused: BTreeSet<String>,
    /// All that were installed at the last look. One that isn't any more leaves nothing here, whatever became of it before.
    here: BTreeSet<String>,
    /// The connections couldn't be read again since the plugins are others.
    unread: bool,
}

/// The name of a package's container. Two servers on two data folders never share one.
pub fn container(root: &Path, package: &str) -> String {
    let root = root.to_string_lossy().to_lowercase();
    let sum = disk::hex(&Sha256::digest(root.as_bytes()));
    format!("{package} {}", &sum[..16])
}

/// The plugins that can be used of all that are installed here, with those that have none and whether another program holds one of them.
/// One is only read again when it is another one.
fn usable(
    root: &Path,
    all: &BTreeMap<String, String>,
    old: &kinds::Plugins,
    none: &mut BTreeMap<String, String>,
) -> (kinds::Plugins, bool) {
    let (mut now, mut is_held) = (BTreeMap::new(), false);
    for (id, folder) in all {
        if let Some(own) = old.get(id).filter(|own| own.folder == *folder) {
            // What runs is what was checked, so one that can't be looked at now goes on.
            let state = installed::state(root, id);
            is_held |= state == Use::Later;
            if matches!(state, Use::Yes | Use::Later) {
                now.insert(id.clone(), Arc::clone(own));
            }
            continue;
        }
        if none.get(id) == Some(folder) {
            continue;
        }
        none.remove(id);
        match installed::plugin(root, id) {
            Ok(Some(own)) => _ = now.insert(id.clone(), Arc::new(own)),
            Err(Use::Later) => is_held = true,
            // The same files can be good again.
            Err(Use::Pulled | Use::Unvouched) => {}
            Ok(None) | Err(_) => _ = none.insert(id.clone(), folder.clone()),
        }
    }
    none.retain(|id, _| all.contains_key(id));
    (now, is_held)
}

impl Plugins {
    /// Finds the plugins of the packages that can be used. Whether another program held something, so it has to look again.
    pub(super) fn look_at_packages(&self) -> bool {
        let root = self.store.root();
        let all = match installed::all(root) {
            Ok(all) => all,
            Err(Use::Later) => return true,
            Err(_) => BTreeMap::new(),
        };
        let (old, mut none) = {
            let packages = lock(&self.packages);
            (packages.brought.clone(), packages.none.clone())
        };
        let (now, mut is_held) = usable(root, &all, &old, &mut none);
        let (is_other, gone) = {
            let mut packages = lock(&self.packages);
            let is_other = packages.brought != now || packages.unread;
            (packages.brought, packages.none) = (now.clone(), none);
            let here = all.into_keys().collect();
            let was = std::mem::replace(&mut packages.here, here);
            let gone: Vec<_> = was.difference(&packages.here).cloned().collect();
            (is_other, gone)
        };
        if is_other {
            let is_unread = !self.values.brings(&now);
            lock(&self.packages).unread = is_unread;
            is_held |= is_unread;
        }
        for id in gone {
            self.clear(id);
        }
        is_held
    }

    /// Takes the container of a package away that isn't here any more, once its last helper has ended.
    fn clear(&self, package: String) {
        let name = container(self.store.root(), &package);
        let threads: Vec<_> = {
            let mut running = lock(&self.running);
            let own = running.iter().filter(|(_, own)| own.one.package == package);
            let ids: Vec<_> = own.map(|(id, _)| id.clone()).collect();
            ids.iter().filter_map(|id| running.remove(id)).collect()
        };
        for own in &threads {
            own.one.end(true);
            self.values.go(&own.one.source);
        }
        let containers = Arc::clone(&self.containers);
        std::thread::spawn(move || {
            // Held until it is gone, so one that comes back at once gets a new one.
            let _one = lock(&containers);
            for own in threads {
                let _ = own.thread.join();
            }
            if let Err(why) = remove_container(&name) {
                log::say(&format!("the container of {package} stays: {why}"));
            }
        });
    }
}
