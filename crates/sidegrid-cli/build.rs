//! Puts the page that draws pictures into a release build. A debug build reads it from the folder, so nothing has to be built before the
//! checks of the code.
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let page = manifest.join("../../target/picture/page.html");
    println!("cargo:rustc-env=PICTURE_PAGE={}", page.display());
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    println!("cargo:rerun-if-changed={}", page.display());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap_or_default()).join("page.html");
    if let Err(error) = fs::copy(&page, out) {
        panic!(
            "{}: {error}. Run npm run build before a release build.",
            page.display()
        );
    }
}
