// The standalone server: the environment variables, the start line on stdout, logs on stderr. Ctrl+C
// stops it gracefully.

use sidegrid_server::{bind, env, folder_move, ServerConfig};

/// Every log line on stderr, as it is.
struct StderrLog;

impl log::Log for StderrLog {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        if record.target() == "server" {
            eprintln!("{}", record.args());
        }
    }

    fn flush(&self) {}
}

#[tokio::main]
async fn main() {
    let _ = log::set_logger(&StderrLog).map(|()| log::set_max_level(log::LevelFilter::Info));
    if env::non_empty("DASHBOARD_DATA_DIR").is_none() {
        // The data folder of a version from before Sidegrid, in the default place.
        match folder_move::move_once(&env::old_data_dir(), &env::default_data_dir(), &[]) {
            Ok(folder_move::Outcome::Moved { files, .. }) => eprintln!("moved {files} files to {}", env::default_data_dir().display()),
            Ok(folder_move::Outcome::Kept(why)) => eprintln!("the old data folder stays for now: {why}"),
            Ok(_) => {}
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
    let cfg = match ServerConfig::from_env() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let bound = match bind(cfg).await {
        Ok(bound) => bound,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    bound
        .serve(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await;
}
