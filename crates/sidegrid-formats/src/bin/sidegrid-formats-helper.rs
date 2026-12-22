//! The helper process that runs a plugin's script, for the tests of this crate: they can only start a program of its own.
fn main() -> std::process::ExitCode {
    sidegrid_scripts::serve()
}
