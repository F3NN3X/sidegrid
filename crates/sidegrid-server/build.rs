//! Lists the built pages in `dist/`, so a release build has them in itself. A debug build reads them from the folder.
use sidegrid_build::write_list;
use std::env;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    write_list("../../dist", "pages.rs");
}
