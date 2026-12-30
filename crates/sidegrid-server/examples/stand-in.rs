//! The server for the browser tests that need a service on the internet: every service is at the address in SIDEGRID_TEST_STAND_IN, on this
//! PC, and nothing goes out.
use std::process::ExitCode;

fn main() -> ExitCode {
    let at = std::env::var("SIDEGRID_TEST_STAND_IN").expect("an address");
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    match sidegrid_server::serve::run(None) {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
