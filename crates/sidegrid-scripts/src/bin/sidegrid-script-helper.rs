//! The helper process on its own, for tests and for hosts that have no command of their own to start it with.
fn main() -> std::process::ExitCode {
    sidegrid_scripts::serve()
}
