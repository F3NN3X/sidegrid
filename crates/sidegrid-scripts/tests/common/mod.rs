//! What the tests that start helpers share.
use sidegrid_scripts::Helper;

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_sidegrid-script-helper");

/// A helper for the scripts of one package. Its AppContainer goes when the last clone of it does, so a test leaves none behind. The
/// name is this run's own, so that no other run has the same one.
pub fn helper(name: &str, args: &[&str]) -> Helper {
    Helper::new(format!("{name} {}", std::process::id()), PROGRAM, args).passing()
}
