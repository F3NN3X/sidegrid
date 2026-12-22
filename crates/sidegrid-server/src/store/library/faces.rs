//! The fonts of the library as people see them: a font is all the files that are called the same inside and are as wide, one for each weight.
//! Whatever names one of its files gets all of them.
use super::font::About;
use super::uses::Uses;
use super::{Library, Listed, Store, find, folder, is_named, one, sort::Sort, told, whole};
use crate::store::{Refused, disk, lock};
use std::fs::Metadata;
use std::path::Path;
use std::sync::Arc;

/// One file of a font.
#[derive(Clone)]
pub struct Face {
    /// Its file in the library.
    pub name: String,
    pub about: Arc<About>,
}

/// Every font there is, by its file.
pub(super) fn all(library: &mut Library, root: &Path) -> Result<Vec<Face>, Refused> {
    let folder = folder(root);
    let there = disk::listed(root, &folder).map_err(super::refused)?;
    let there = there
        .into_iter()
        .filter(|(name, _)| is_named(name, "woff2"));
    let face = |(name, about): (String, Metadata)| {
        let own = one(library, &name, &folder.join(&name), &about);
        let about = own.font.filter(|_| own.problem.is_none())?;
        Some(Face { name, about })
    };
    Ok(there.filter_map(face).collect())
}

fn is_same(a: &About, b: &About) -> bool {
    !a.family.is_empty()
        && a.is_google == b.is_google
        && a.width == b.width
        && a.family.eq_ignore_ascii_case(&b.family)
}

/// This one with the others of its font, each in a weight that none before it has.
pub(super) fn with(first: &Face, all: &[Face]) -> Vec<Face> {
    let mut found = vec![first.clone()];
    for own in all.iter().filter(|own| is_same(&own.about, &first.about)) {
        let is_beside = |other: &Face| {
            let (a, b) = (&own.about, &other.about);
            a.slant != b.slant || a.weight.0 > b.weight.1 || b.weight.0 > a.weight.1
        };
        if found.iter().all(is_beside) {
            found.push(own.clone());
        }
    }
    found
}

/// The fonts with their files. When two of the same name have the same weight, nobody can say which the others belong to: then each file is by
/// itself, so none goes with another one. The first of each is the one it is named by: upright, and as near to the usual weight as there is.
pub(super) fn fonts(all: &[Face]) -> Vec<Vec<Face>> {
    let mut left = all.to_vec();
    left.sort_by_key(|Face { name, about }| {
        let (from, to) = about.weight;
        (
            about.slant,
            400_u16.clamp(from, to).abs_diff(400),
            name.len(),
            name.clone(),
        )
    });
    let mut found = Vec::new();
    while let Some(first) = left.first() {
        let mut own = with(first, all);
        let same = all.iter().filter(|own| is_same(&own.about, &first.about));
        if own.len() < same.count() {
            own.truncate(1);
        }
        left.retain(|face| own.iter().all(|taken| taken.name != face.name));
        found.push(own);
    }
    found
}

/// What is drawn with any of these files, whichever file of the font it names.
pub(super) fn uses_of(font: &[Face], all: &[Face], uses: &Uses) -> Vec<super::Use> {
    let is_in = |own: &Face| font.iter().any(|face| face.name == own.name);
    let mut found: Vec<super::Use> = Vec::new();
    for own in all {
        let named = uses.of(&own.name);
        if named.is_empty() || !with(own, all).iter().any(is_in) {
            continue;
        }
        for one in named {
            if !found.contains(one) {
                found.push(one.clone());
            }
        }
    }
    found
}

/// Has each font stand in the list once, by its first file.
pub(super) fn together(listed: &mut Vec<Listed>, all: &[Face], uses: &Uses) {
    for font in fonts(all) {
        let is_other = |own: &Listed| font[1..].iter().any(|face| face.name == own.name);
        let more: u64 = listed
            .iter()
            .filter(|own| is_other(own))
            .map(|own| own.bytes)
            .sum();
        listed.retain(|own| !is_other(own));
        if let Some(own) = listed.iter_mut().find(|own| own.name == font[0].name) {
            own.bytes += more;
            own.uses = uses_of(&font, all, uses);
            own.told = told(&own.uses, &uses.unsure);
            own.faces = font;
        }
    }
}

impl Store {
    /// The files of the font that something names, that one first. `name` is without its ending.
    pub fn font(&self, name: &str) -> Result<Vec<Face>, Refused> {
        let mut library = lock(&self.library);
        let _inside = self.enter();
        let all = all(&mut library, &self.root)?;
        let file = format!("{name}.woff2");
        let first = all.iter().find(|own| own.name.eq_ignore_ascii_case(&file));
        Ok(with(first.ok_or(Refused::Missing)?, &all))
    }

    /// The bytes of one of the files of the font that something names.
    pub fn face(&self, name: &str, file: &str) -> Result<Vec<u8>, Refused> {
        let all = self.font(name)?;
        let own = all
            .iter()
            .find(|own| own.name == file)
            .ok_or(Refused::Missing)?;
        let _inside = self.enter();
        let (path, _) = find(&self.root, &own.name)?;
        let bytes = whole(&self.root, &path)?;
        // It can be another one by now.
        (Sort::of(&bytes) == Some(Sort::Font))
            .then_some(bytes)
            .ok_or(Refused::Missing)
    }

    /// The font from Google with this name, when it is here already: the first file of it.
    pub fn from_google(&self, family: &str) -> Result<Option<String>, Refused> {
        let mut library = lock(&self.library);
        let _inside = self.enter();
        let all = all(&mut library, &self.root)?;
        let is_it = |font: &&Vec<Face>| font[0].about.is_google && font[0].about.family == family;
        Ok(fonts(&all)
            .iter()
            .find(is_it)
            .map(|font| font[0].name.clone()))
    }
}
