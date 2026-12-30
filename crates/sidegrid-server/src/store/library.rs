//! The library: the pictures, videos and fonts of the user's own, in `mine/files/`. They are named by the server, known by their bytes,
//! and thrown away only when what uses them was told. What lies there by hand is listed too.
mod bare;
mod faces;
mod font;
mod made;
mod parts;
mod sort;
pub(super) mod uses;

pub use bare::bare;
pub use faces::Face;
pub use font::{LARGEST as LARGEST_FONT, pack};
pub use made::{LARGEST_SIDE, made_again};
pub use uses::Use;

use super::{Kind, Refused, Store, beside, disk, lock, text, trash};
use crate::clock;
use made::{Size, made, small};
use sidegrid_formats::names::{device, is_id};
use sidegrid_formats::pixels;
use sidegrid_formats::types::WireLibraryFileKind;
use sort::Sort;
use std::collections::{BTreeSet, HashMap};
use std::fs::{File, Metadata};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;
use uses::Uses;

const FOLDER: &str = "mine/files";
/// How wide a picture that a source found is made, in px. The page asks for one of these (web/engine/theme/sized.ts).
pub const WIDTHS: [u32; 7] = [160, 320, 480, 640, 960, 1280, 1920];

/// The one of them for a picture that is drawn this wide.
pub fn width_for(wide: u32) -> u32 {
    let found = WIDTHS.into_iter().find(|own| *own >= wide);
    found.unwrap_or(WIDTHS[WIDTHS.len() - 1])
}
/// The largest file of one, in bytes.
const MOST_FOUND: u64 = 20 * 1024 * 1024;
/// Where a picture is that a source found: it isn't read before a page draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    File(PathBuf),
    /// By its name in the library.
    Library(String),
}

/// The word for it in the trash.
const FILES: &str = "files";
/// The small ones the studio shows, by the version of what they were made from.
const SMALL: &str = "cache/library";
/// A file that is larger is never read whole, so nobody gets it: in bytes.
pub const LARGEST: u64 = sidegrid_formats::LARGEST_FILE;
/// A file is read this far to say what it is. A camera can write much before the size of its picture.
const HEAD: u64 = 1024 * 1024;
/// How long a name that is made here can be, without its ending.
const LONGEST: usize = 40;

/// What is known of a file without its name.
#[derive(Clone)]
struct Known {
    kind: WireLibraryFileKind,
    size: Option<(u32, u32)>,
    font: Option<Arc<font::About>>,
    problem: Option<String>,
}

pub struct Listed {
    pub name: String,
    pub kind: WireLibraryFileKind,
    pub bytes: u64,
    /// In seconds since 1970.
    pub changed: Option<u64>,
    pub size: Option<(u32, u32)>,
    /// None for what isn't the library's to throw away: a folder or a link.
    pub version: Option<String>,
    /// The same word for files with the same bytes.
    pub same: Option<String>,
    /// What it says of itself, when it is a font.
    font: Option<Arc<font::About>>,
    /// The files of a font, itself the first. Of all else there are none.
    pub faces: Vec<Face>,
    pub problem: Option<String>,
    pub uses: Vec<Use>,
    pub told: Option<String>,
}

/// What was found out about files, by the version of each. Held while the library is changed: one change at a time.
#[derive(Default)]
pub struct Library {
    known: HashMap<String, Known>,
    /// The bytes of those that are as long as another one.
    content: HashMap<String, String>,
}

fn refused(e: std::io::Error) -> Refused {
    disk::refused(&e)
}

fn folder(root: &Path) -> PathBuf {
    root.join(FOLDER)
}

/// Another one when the file is, without a look into it. It stays the same when the file is moved.
fn version(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    beside::stamp(path).map(|stamp| disk::version(format!("{name} {stamp}").as_bytes()))
}

/// The version of a file that is there, and where it is. A name that isn't in the list is no name, so no path comes from outside.
fn find(root: &Path, name: &str) -> Result<(PathBuf, String), Refused> {
    let folder = folder(root);
    let all = disk::names(root, &folder).map_err(refused)?;
    let own = all.iter().find(|own| own.eq_ignore_ascii_case(name));
    let path = folder.join(own.ok_or(Refused::Missing)?);
    if disk::has_link(root, &path) {
        return Err(Refused::Link);
    }
    let version = version(&path).ok_or(Refused::Missing)?;
    Ok((path, version))
}

fn whole(root: &Path, path: &Path) -> Result<Vec<u8>, Refused> {
    if std::fs::metadata(path).map_err(refused)?.len() > LARGEST {
        return Err(Refused::Unusable(too_large()));
    }
    disk::read(root, path)
        .map_err(refused)?
        .ok_or(Refused::Missing)
}

fn too_large() -> String {
    format!("It is larger than {} MB.", LARGEST / 1024 / 1024)
}

/// Whether a display can ask for a file with this name.
fn is_plain(name: &str) -> bool {
    let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    !name.starts_with('.') && name.chars().all(fits)
}

/// Whether a screen can name it, and gets what the name says. One that was put there by hand can be called anything.
fn is_named(name: &str, ending: &str) -> bool {
    is_plain(name)
        && name
            .strip_suffix(ending)
            .is_some_and(|front| front.ends_with('.'))
}

/// What a file is, by its first bytes, and what is wrong with it as far as they say.
fn known(path: &Path, bytes: u64) -> std::io::Result<Known> {
    let mut head = Vec::new();
    disk::retry(|| File::open(path))?
        .take(HEAD)
        .read_to_end(&mut head)?;
    let Some(sort) = Sort::of(&head) else {
        return Ok(Known {
            kind: WireLibraryFileKind::Other,
            size: None,
            font: None,
            problem: Some(sort::why_not(&head)),
        });
    };
    let size = match sort {
        Sort::Picture(ending) => pixels(&head, ending),
        _ => None,
    };
    let font = match sort {
        // What is asked for is anywhere in it.
        Sort::Font if bytes <= LARGEST => Some(font::about(&disk::retry(|| std::fs::read(path))?)),
        _ => None,
    };
    let problem = match sort {
        _ if bytes > LARGEST => Some(too_large()),
        Sort::Picture(_) => match size {
            None | Some((0, _) | (_, 0)) => {
                Some("Missing file dimensions. Export the file again.".into())
            }
            Some((width, height)) if width.max(height) > LARGEST_SIDE => Some(format!(
                "It is {width} × {height} px, and no display draws more than {LARGEST_SIDE} px on a side."
            )),
            Some(_) => None,
        },
        Sort::Icon => sort::clean(&head).err(),
        Sort::Font => font.as_ref().and_then(|own| own.clone().err()),
        Sort::Video(_) => None,
    };
    Ok(Known {
        kind: sort.kind(),
        size,
        font: font.and_then(Result::ok).map(Arc::new),
        problem,
    })
}

/// Stands for all that has to be told before a file goes. None: nothing uses it.
fn told(uses: &[Use], unsure: &[Use]) -> Option<String> {
    let mut all = DefaultHasher::new();
    (uses, unsure).hash(&mut all);
    let is_none = uses.is_empty() && unsure.is_empty();
    (!is_none).then(|| format!("{:016x}", all.finish()))
}

/// Where it is used, in a few words.
fn say(uses: &[Use]) -> String {
    let one = |own: &Use| {
        own.title
            .as_ref()
            .or(own.id.as_ref())
            .map_or(own.kind, |t| t)
            .to_string()
    };
    let mut all: Vec<_> = uses.iter().map(one).collect();
    all.dedup();
    let more = all.len().saturating_sub(3);
    all.truncate(3);
    let more = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    match all.is_empty() {
        true => "Can't check file usage. Resolve unreadable items first.".into(),
        false => format!("This is used in {}{more}.", all.join(", ")),
    }
}

/// A name in small letters, digits and dashes, from the one a file had. The letters that people have in names are written out.
fn plain(name: &str) -> String {
    let own = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let own = own.rsplit_once('.').map_or(own, |(front, _)| front);
    let mut plain = String::new();
    for letter in own.to_lowercase().chars() {
        match letter {
            'a'..='z' | '0'..='9' => plain.push(letter),
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => plain.push('a'),
            'è' | 'é' | 'ê' | 'ë' => plain.push('e'),
            'ì' | 'í' | 'î' | 'ï' => plain.push('i'),
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => plain.push('o'),
            'ù' | 'ú' | 'û' | 'ü' => plain.push('u'),
            'ç' => plain.push('c'),
            'ñ' => plain.push('n'),
            'æ' => plain.push_str("ae"),
            'ß' => plain.push_str("ss"),
            _ if plain.is_empty() || plain.ends_with('-') => {}
            _ => plain.push('-'),
        }
    }
    plain.truncate(LONGEST);
    let plain = plain.trim_end_matches('-');
    if is_id(plain) && !device(plain) {
        plain.to_string()
    } else {
        "file".to_string()
    }
}

impl Store {
    /// Whoever asks holds the gate already.
    fn uses(&self) -> Result<Uses, Refused> {
        let mut uses = Uses::default();
        for kind in Kind::ALL {
            for (doc, bytes) in self.each(kind)? {
                let found = bytes.and_then(|b| text::usable(&b, doc.format()).ok());
                uses.look(&doc, found.as_ref());
            }
        }
        Ok(uses)
    }

    /// Every file there is, and the documents that can't be read now.
    pub fn library(&self) -> Result<(Vec<Listed>, Vec<Use>), Refused> {
        let mut library = lock(&self.library);
        let _inside = self.enter();
        let uses = self.uses()?;
        let root = &self.root;
        let folder = folder(root);
        let mut all = Vec::new();
        let mut versions = BTreeSet::new();
        for (name, about) in disk::listed(root, &folder).map_err(refused)? {
            if disk::is_new(&name) {
                continue;
            }
            let path = folder.join(&name);
            let own = one(&mut library, &name, &path, &about);
            versions.extend(own.version.clone());
            all.push(Listed {
                uses: uses.of(&name).to_vec(),
                told: told(uses.of(&name), &uses.unsure),
                ..own
            });
        }
        library
            .known
            .retain(|version, _| versions.contains(version));
        library
            .content
            .retain(|version, _| versions.contains(version));
        alike(&mut library, root, &folder, &mut all);
        let fonts = faces::all(&mut library, root)?;
        faces::together(&mut all, &fonts, &uses);
        // What was made for one that isn't there any more is of no use.
        let made = root.join(SMALL);
        for name in disk::names(root, &made).unwrap_or_default() {
            if name
                .split('.')
                .next()
                .is_none_or(|own| !versions.contains(own))
            {
                let _ = disk::remove(root, &made.join(name));
            }
        }
        Ok((all, uses.unsure))
    }

    /// The bytes of a file of the library, as it lies there.
    pub fn of_library(&self, name: &str) -> Result<Vec<u8>, Refused> {
        let _inside = self.enter();
        let (path, _) = find(&self.root, name)?;
        whole(&self.root, &path)
    }

    /// Adds a file: what it is called from now on, and whether the very same was there already. A picture is made only as large as it has to
    /// be to fill this width and height. Videos stay as they are, and so do fonts but for how they are packed.
    pub fn add_to_library(
        &self,
        name: &str,
        bytes: &[u8],
        (width, height): (u32, u32),
    ) -> Result<(String, bool), Refused> {
        let packed;
        let bytes = if font::is_open(bytes) {
            packed = font::pack(bytes, None).map_err(Refused::Unusable)?;
            &packed
        } else {
            bytes
        };
        let sort = Sort::of(bytes).ok_or_else(|| Refused::Unusable(sort::why_not(bytes)))?;
        if sort == Sort::Font {
            font::about(bytes).map_err(Refused::Unusable)?;
        }
        let (ending, made) = match sort {
            Sort::Picture(ending) => made(bytes, ending, Size::Fills(width, height))?,
            Sort::Icon => (
                sort.ending(),
                sort::clean(bytes).map_err(Refused::Unusable)?,
            ),
            _ if !sort::is_whole(sort, bytes) => {
                let say = "File damaged or incomplete. Get a new copy.";
                return Err(Refused::Unusable(say.into()));
            }
            _ => (sort.ending(), bytes.to_vec()),
        };
        let _one = lock(&self.library);
        let _inside = self.enter_to_change()?;
        let root = &self.root;
        let folder = folder(root);
        let there = disk::listed(root, &folder).map_err(refused)?;
        for (own, about) in &there {
            let is_as_long = about.is_file() && about.len() == made.len() as u64;
            if is_as_long
                && is_named(own, ending)
                && disk::read(root, &folder.join(own)).is_ok_and(|b| b.as_ref() == Some(&made))
            {
                return Ok((own.clone(), true));
            }
        }
        let mut taken: BTreeSet<_> = there
            .into_iter()
            .map(|(name, _)| name.to_lowercase())
            .collect();
        let uses = self.uses()?;
        if let Some(name) = self.back_from_trash((&made, ending), &taken, &uses)? {
            return Ok((name, false));
        }
        // Whatever names a file that isn't there meant that one, and one in the trash can come back.
        taken.extend(uses.names().cloned());
        for time in trash::all(root) {
            let gone = disk::names(root, &time.join(FILES)).map_err(refused)?;
            taken.extend(gone.into_iter().map(|name| name.to_lowercase()));
        }
        let front = plain(name);
        let mut names = (1..).map(|n| match n {
            1 => format!("{front}.{ending}"),
            n => format!("{front}-{n}.{ending}"),
        });
        let name = names.find(|name| !taken.contains(name)).unwrap_or_default();
        let file = folder.join(&name);
        self.change(|| {
            let new = disk::make_new(root, &file, &made).map_err(refused)?;
            disk::take(root, &new, &file).map_err(|e| {
                let _ = disk::remove(root, &new);
                refused(e)
            })
        })?;
        Ok((name, false))
    }

    /// Adds the files of one font, or none of them. What the first is called from now on.
    pub fn add_font(&self, files: &[(String, Vec<u8>)]) -> Result<String, Refused> {
        let (mut first, mut new) = (None, Vec::new());
        for (name, bytes) in files {
            match self.add_to_library(name, bytes, (1, 1)) {
                Ok((name, had)) => {
                    new.extend((!had).then(|| name.clone()));
                    first.get_or_insert(name);
                }
                Err(why) => {
                    let _one = lock(&self.library);
                    let _inside = self.enter();
                    for name in new {
                        let _ = disk::remove(&self.root, &folder(&self.root).join(name));
                    }
                    return Err(why);
                }
            }
        }
        first.ok_or(Refused::Missing)
    }

    /// Throws a file away, and a font with all its files. `knows` is what the user was told of what uses it: when that is another by now, it stays.
    pub fn delete_from_library(
        &self,
        name: &str,
        from: &str,
        knows: Option<&str>,
    ) -> Result<(), Refused> {
        let mut library = lock(&self.library);
        // Nothing is saved between the look and the end of it.
        let _alone = self.change_alone()?;
        let _inside = self.enter();
        let root = &self.root;
        let (path, version) = find(root, name)?;
        if version != from {
            return Err(Refused::Stale(Some(version)));
        }
        let uses = self.uses()?;
        let all = faces::all(&mut library, root)?;
        let fonts = faces::fonts(&all);
        let font = fonts
            .iter()
            .find(|font| folder(root).join(&font[0].name) == path);
        let used = font.map_or_else(
            || uses.of(name).to_vec(),
            |font| faces::uses_of(font, &all, &uses),
        );
        if told(&used, &uses.unsure).as_deref() != knows {
            return Err(Refused::Used(say(&used)));
        }
        let more = font.map_or(&[][..], |font| &font[1..]);
        self.change(|| {
            let top = root.join(trash::FOLDER);
            let stamp = clock::stamp(clock::now());
            let to = disk::new_folder(root, &top, &stamp, "").map_err(refused)?;
            let to = to.join(FILES);
            let own = path.file_name().unwrap_or_default();
            disk::take(root, &path, &to.join(own)).map_err(|e| {
                disk::remove_empty(&top, &to);
                refused(e)
            })?;
            for Face { name, .. } in more {
                disk::take(root, &folder(root).join(name), &to.join(name)).map_err(refused)?;
            }
            Ok(())
        })
    }

    /// Has the file back that was thrown away and is the same as this one, when its name is free: what named it finds it again. Of several
    /// the one that something names, or else the last one. It is the same as what is kept, not as what was given: that has more in it.
    fn back_from_trash(
        &self,
        (made, ending): (&[u8], &str),
        taken: &BTreeSet<String>,
        uses: &Uses,
    ) -> Result<Option<String>, Refused> {
        let root = &self.root;
        let mut found: Option<(PathBuf, String)> = None;
        for time in trash::all(root).into_iter().rev() {
            let folder = time.join(FILES);
            for (name, about) in disk::listed(root, &folder).map_err(refused)? {
                let is_used = !uses.of(&name).is_empty();
                let is_free = !taken.contains(&name.to_lowercase());
                let is_as_long = about.is_file() && about.len() == made.len() as u64;
                if !(is_free && is_as_long && is_named(&name, ending))
                    || (found.is_some() && !is_used)
                {
                    continue;
                }
                let path = folder.join(&name);
                let is_same = disk::read(root, &path).is_ok_and(|own| own.as_deref() == Some(made));
                // One that was put there by hand could have been of no use.
                if !is_same || !known(&path, about.len()).is_ok_and(|own| own.problem.is_none()) {
                    continue;
                }
                if is_used {
                    self.back(&path, &self::folder(root).join(&name))?;
                    return Ok(Some(name));
                }
                found = Some((path, name));
            }
        }
        let Some((path, name)) = found else {
            return Ok(None);
        };
        self.back(&path, &self::folder(root).join(&name))?;
        Ok(Some(name))
    }

    fn back(&self, from: &Path, to: &Path) -> Result<(), Refused> {
        let root = &self.root;
        self.change(|| disk::take(root, from, to).map_err(refused))?;
        disk::remove_empty(&root.join(trash::FOLDER), from.parent().unwrap_or(from));
        Ok(())
    }

    /// The file that was thrown away with this name and in this version is there again, and so are those that went with it.
    pub fn put_back_in_library(&self, name: &str, from: &str) -> Result<(), Refused> {
        let _one = lock(&self.library);
        let _inside = self.enter_to_change()?;
        let root = &self.root;
        for time in trash::all(root).into_iter().rev() {
            let folder = time.join(FILES);
            let all = disk::names(root, &folder).map_err(refused)?;
            let own = all.into_iter().find(|own| own == name);
            let Some(path) = own.map(|own| folder.join(own)) else {
                continue;
            };
            if version(&path).as_deref() != Some(from) {
                continue;
            }
            let to = self::folder(root).join(name);
            if !disk::is_missing(&to) {
                let say = "Name already in use. Choose another.";
                return Err(Refused::Unusable(say.into()));
            }
            self.back(&path, &to)?;
            // What went in one go with a font are its other files.
            for name in disk::names(root, &folder).unwrap_or_default() {
                let to = self::folder(root).join(&name);
                if disk::is_missing(&to) {
                    self.back(&folder.join(&name), &to)?;
                }
            }
            return Ok(());
        }
        Err(Refused::Missing)
    }

    /// A file as a page draws with it, with its type: that is what its bytes are, whatever it is called.
    pub fn library_file(&self, name: &str) -> Result<(&'static str, Vec<u8>), Refused> {
        let _inside = self.enter();
        let (path, _) = find(&self.root, name)?;
        let bytes = whole(&self.root, &path)?;
        let sort = Sort::of(&bytes).ok_or(Refused::Missing)?;
        let bytes = match sort {
            // One that was put there by hand can have anything in it.
            Sort::Icon => sort::clean(&bytes).map_err(Refused::Unusable)?,
            _ => bytes,
        };
        Ok((sort.ending(), bytes))
    }

    /// A picture of the library for Windows itself: how its file ends, and its bytes.
    pub fn for_windows(&self, name: &str) -> Result<(&'static str, Vec<u8>), Refused> {
        let (_, bytes) = self.library_file(name)?;
        match Sort::of(&bytes) {
            Some(Sort::Picture(ending)) => made::for_windows(bytes, ending),
            _ => Err(Refused::Missing),
        }
    }

    /// A picture that a source found, this wide: one of [`WIDTHS`]. Never larger than it is.
    pub fn picture_in_size(
        &self,
        place: &Place,
        wide: u32,
    ) -> Result<(&'static str, Vec<u8>), Refused> {
        let bytes = match place {
            Place::Library(name) => self.library_file(name)?.1,
            Place::File(path) => {
                let file = File::open(path).map_err(|_| Refused::Missing)?;
                let mut bytes = Vec::new();
                let read = file.take(MOST_FOUND + 1).read_to_end(&mut bytes);
                read.map_err(|_| Refused::Missing)?;
                bytes
            }
        };
        let is_fine = bytes.len() as u64 <= MOST_FOUND;
        let sort = Sort::of(&bytes).filter(|_| is_fine);
        let Some(Sort::Picture(ending)) = sort else {
            return Err(Refused::Missing);
        };
        made(&bytes, ending, Size::Fills(wide, 1))
    }

    /// A picture small, for the studio's list. It is kept until the file is another one.
    pub fn small_from_library(&self, name: &str) -> Result<(&'static str, Vec<u8>), Refused> {
        let root = &self.root;
        let (path, version) = self.within(|root| find(root, name))?;
        let file = |ending: &str| root.join(SMALL).join(format!("{version}.{ending}"));
        for ending in ["jpg", "webp"] {
            if let Ok(Some(bytes)) = disk::read(root, &file(ending)) {
                return Ok((ending, bytes));
            }
        }
        let bytes = self.within(|root| whole(root, &path))?;
        let Some(Sort::Picture(ending)) = Sort::of(&bytes) else {
            return Err(Refused::Missing);
        };
        let (ending, made) = small(&bytes, ending)?;
        // Without it, it is made again.
        let _ = disk::write(root, &file(ending), &made);
        Ok((ending, made))
    }
}

/// What can be said of one thing in the folder by itself.
fn one(library: &mut Library, name: &str, path: &Path, about: &Metadata) -> Listed {
    let changed = about.modified().ok();
    let changed = changed.and_then(|at| Some(at.duration_since(UNIX_EPOCH).ok()?.as_secs()));
    let other = |problem: &str| Known {
        kind: WireLibraryFileKind::Other,
        size: None,
        font: None,
        problem: Some(problem.into()),
    };
    let mut version = version(path).filter(|_| about.is_file());
    let found = if about.file_type().is_symlink() {
        version = None;
        other("Links aren't supported here. Add the original file.")
    } else if about.is_dir() {
        other("Add individual files instead of the folder.")
    } else if let Some(own) = version.as_ref().and_then(|v| library.known.get(v)) {
        own.clone()
    } else {
        match known(path, about.len()) {
            Ok(found) => {
                if let Some(version) = &version {
                    library.known.insert(version.clone(), found.clone());
                }
                found
            }
            // The next look finds it.
            Err(e) => other(&format!("It can't be read now: {e}")),
        }
    };
    let unnamed = || {
        let say = "Rename the file using letters, digits, dots and hyphens.";
        (!is_plain(name)).then(|| say.to_string())
    };
    Listed {
        name: name.to_string(),
        kind: found.kind,
        bytes: if about.is_file() { about.len() } else { 0 },
        changed,
        size: found.size,
        version,
        same: None,
        font: found.font,
        faces: Vec::new(),
        problem: found.problem.or_else(unnamed),
        uses: Vec::new(),
        told: None,
    }
}

/// Finds those with the same bytes. Only files of the same length are read for that.
fn alike(library: &mut Library, root: &Path, folder: &Path, all: &mut [Listed]) {
    let mut lengths: HashMap<u64, usize> = HashMap::new();
    for one in all.iter().filter(|one| one.version.is_some()) {
        *lengths.entry(one.bytes).or_default() += 1;
    }
    let mut contents: HashMap<String, usize> = HashMap::new();
    for one in all.iter_mut() {
        let Some(version) = one.version.as_ref() else {
            continue;
        };
        if lengths[&one.bytes] < 2 || one.bytes > LARGEST {
            continue;
        }
        if !library.content.contains_key(version) {
            let Ok(Some(bytes)) = disk::read(root, &folder.join(&one.name)) else {
                continue;
            };
            library
                .content
                .insert(version.clone(), disk::version(&bytes));
        }
        one.same = library.content.get(version).cloned();
        *contents
            .entry(one.same.clone().unwrap_or_default())
            .or_default() += 1;
    }
    for one in all {
        one.same = one.same.take().filter(|same| contents[same] > 1);
    }
}

#[test]
fn a_name_from_outside_is_never_a_path() {
    for (given, name) in [
        ("Desk Photo (1).JPG", "desk-photo-1"),
        ("..\\..\\state\\Blåbær.png", "blabaer"),
        ("../../x.y/con.png", "file"),
        ("名前.png", "file"),
        ("", "file"),
    ] {
        assert_eq!(plain(given), name, "{given}");
    }
}
