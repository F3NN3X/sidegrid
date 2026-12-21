//! The desktop app: it starts the server and keeps it running, and shows the studio from it. It stays in the tray.
// No console window beside the app in a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod one;
mod quit;
mod running;
mod server;
mod studio;
mod tray;

use server::Keeper;
use sidegrid_server::pc::session;
use sidegrid_server::{folder, log};
use std::process::ExitCode;
use tauri::{Manager, RunEvent};

/// Starts in the tray, without a window: the server starts it like this after a crash.
const HIDDEN: &str = "--hidden";
/// Has the app that runs quit, and its server: the installer does this before it replaces them.
const QUIT: &str = "--quit";
/// With `npm run app`, and only in a debug build: the pages come from vite, and the server stops with the app, so both can be built again.
const DEV: &str = "--dev";

fn main() -> ExitCode {
    let has = |flag: &str| std::env::args().any(|a| a == flag);
    let (hidden, dev) = (has(HIDDEN), cfg!(debug_assertions) && has(DEV));
    let root = match folder::find() {
        Ok(root) => root,
        Err(why) => {
            log::say(&why);
            return ExitCode::from(2);
        }
    };
    if has(QUIT) {
        return quit::run(&root);
    }
    let Some(only) = one::Only::claim(&root, !hidden) else {
        return ExitCode::SUCCESS;
    };
    log::open(&root, "app");
    // Only to know of it: what is gone at the end of the session is not started again.
    session::watch(|| {});

    let keeper = Keeper::new(root, dev, !hidden);
    let app = tauri::Builder::default()
        .manage(keeper)
        .setup(move |app| {
            tray::create(app.handle())?;
            let handle = app.handle().clone();
            let quits = handle.clone();
            only.when_asked(move || studio::open(&handle), move || quits.exit(0));
            let handle = app.handle().clone();
            std::thread::spawn(move || handle.state::<Keeper>().keep(&handle));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("the app could not start");
    app.run(|app, event| match event {
        // The last window closed: the app and the server go on in the tray.
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        // Quit, the end of the session, or an installer that closes the app: the server is not to start it again.
        RunEvent::Exit => app.state::<Keeper>().stop(),
        _ => {}
    });
    ExitCode::SUCCESS
}
