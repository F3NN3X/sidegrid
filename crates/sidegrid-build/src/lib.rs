//! Which Sidegrid this build is: the preview, the real one, or one that only tries updates. `app.json` beside this says it, and nothing
//! else does: the names, the folder, the port and where updates come from follow from it, also for the installer and a release
//! (`tools/release/names.mjs`).

use std::path::{Path, PathBuf};
use std::{env, fmt::Write, fs};

pub struct Build {
    /// What Windows and the user call it.
    pub name: &'static str,
    /// The app's file, without its end.
    pub program: &'static str,
    /// Its folder in the user's local app data. The real one's is InfoPanel Studio 1.4's own, where it only has `v2`.
    pub folder: &'static str,
    /// Where the server listens when the settings don't say.
    pub port: u16,
    /// What the names of its scripts' AppContainers begin with. One that is taken off the PC removes all of its own.
    pub scripts: &'static str,
}

/// Where this build looks for new versions. Not a word of where another one looks is in the program (`tools/release/built.mjs`).
pub struct Updates {
    /// What the file of its installer begins with.
    pub installer: &'static str,
    /// Where its lists of versions are: on our site, and in this release at GitHub.
    pub site: &'static str,
    pub lists: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/app.rs"));

/// Every file in a folder, with its bytes, as a list in a file of the build. For the build scripts of what has pages in itself.
pub fn write_list(folder: &str, file: &str) {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let folder = manifest.join(folder);
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut code = String::from("&[\n");
    list(&folder, "", &mut code);
    code.push_str("]\n");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join(file);
    if let Err(error) = fs::write(&out, code) {
        panic!("cannot write {}: {error}", out.display());
    }
}

fn list(folder: &Path, name: &str, code: &mut String) {
    let mut inside: Vec<_> = fs::read_dir(folder)
        .unwrap_or_else(|e| {
            panic!(
                "{}: {e}. Run npm run build before a release build.",
                folder.display()
            )
        })
        .flatten()
        .collect();
    inside.sort_by_key(|e| e.file_name());
    for entry in inside {
        let path = entry.path();
        let name = format!("{name}{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            list(&path, &format!("{name}/"), code);
        } else {
            let _ = writeln!(code, "    ({name:?}, include_bytes!({path:?})),");
        }
    }
}
