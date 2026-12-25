//! Which Sidegrid this build is: the preview, the real one, or one that only tries updates. `app.json` beside this says it, and nothing
//! else does: the names, the folder, the port and where updates come from follow from it, also for the installer and a release
//! (`tools/release/names.mjs`).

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
