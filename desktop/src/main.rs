//! The desktop app: it starts the server and keeps it running, and shows the studio from it. It stays in the tray.
// No console window beside the app in a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod came;
mod closing;
mod covered;
mod displays;
mod engine;
mod fault;
mod fingers;
mod install;
mod installed;
mod keep;
mod login;
mod numbers;
mod one;
mod places;
mod quit;
mod registry;
mod releases;
mod rescue;
mod running;
mod server;
mod sites;
mod still;
mod terminal;
mod touch;
mod tray;
mod updater;
mod windows;

use closing::Closing;
use displays::Displays;
use engine::Engine;
use fingers::Fingers;
use places::Places;
use rescue::Rescue;
use server::{Keeper, Wanted};
use sidegrid_server::pc::session;
use sidegrid_server::{folder, log, store};
use sites::Sites;
use std::process::ExitCode;
use std::time::Duration;
use tauri::{AppHandle, Manager, RunEvent, Runtime};
use updater::Updates;

/// Starts in the tray, without a window: the server starts it like this after a crash.
const HIDDEN: &str = "--hidden";
/// Has the app that runs quit, and its server: the installer does this before it replaces them.
const QUIT: &str = "--quit";
/// What the copy that installed an update starts the app with: it goes on with no other then, also when that couldn't be written down.
const UPDATED: &str = "--updated";
/// Takes the `sidegrid` command out of the terminal again: the uninstaller does this.
const FORGET_TERMINAL: &str = "--forget-terminal";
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
    if has(FORGET_TERMINAL) {
        let own = std::env::current_exe();
        let done = own.and_then(|own| terminal::forget(own.parent().unwrap_or(&own)));
        return done.map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS);
    }
    if let Some(at) = std::env::args().position(|a| a == install::INSTALL) {
        let app = std::env::args().nth(at + 1);
        let name = context::<tauri::Wry>().package_info().name.clone();
        return install::run(&root, &name, app.and_then(|app| app.parse().ok()));
    }
    if !has(UPDATED) && install::is_halfway(&root, !hidden) {
        return ExitCode::SUCCESS;
    }
    let only = match one::Only::claim(&root, !hidden) {
        Ok(only) => only,
        Err(other) => {
            if !hidden {
                one::say_why(other, &context::<tauri::Wry>().package_info().name);
            }
            return match other {
                one::Other::Unknown => ExitCode::FAILURE,
                _ => ExitCode::SUCCESS,
            };
        }
    };
    // Before anything is written there: then it wouldn't be the first start any more.
    let is_first = store::disk::is_missing(&root);
    if !came::first(&root) {
        return ExitCode::SUCCESS;
    }
    log::open(&root, "app");
    came::settle(&root);
    if is_first {
        came::starts_as_1(&root);
    }
    // Only to know of it: what is gone at the end of the session is not started again.
    session::watch(|| {});

    let places = Places::read(root.clone());
    // Only the tray then. A second start still opens it.
    let (settings, _) = store::settings(&root, Duration::ZERO);
    let opens = settings.start.and_then(|start| start.open) != Some(false);
    let note = install::note(&root);
    let keeper = Keeper::new(root, dev, !hidden && opens);
    let engine = Engine::default();
    if let Some(mut note) = note.clone() {
        // The windows that the update closed.
        for (label, at) in std::mem::take(&mut note.windows) {
            Wanted::of(&label)
                .into_iter()
                .for_each(|one| keeper.want(one));
            at.into_iter().for_each(|at| engine.was_at(&label, at));
        }
        // Once: the rest of it stays until somebody read it.
        let _ = install::write_note(keeper.root(), &note);
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(keeper)
        .manage(places)
        .manage(Closing::default())
        .manage(engine)
        .manage(Updates::after(note))
        .manage(Rescue::default())
        .manage(windows::Making::default())
        .manage(Displays::default())
        .manage(Fingers::default())
        .manage(Sites::default())
        .register_uri_scheme_protocol(rescue::SCHEME, |_, asked| rescue::file(asked.uri().path()))
        .register_uri_scheme_protocol(numbers::SCHEME, |_, asked| {
            numbers::number(asked.uri().path())
        })
        .register_uri_scheme_protocol(keep::SCHEME, |_, asked| keep::page(asked.uri().path()))
        .invoke_handler(tauri::generate_handler![
            windows::open_settings,
            windows::open_help,
            windows::open_place,
            windows::open_first_start,
            windows::settings_changed,
            windows::open_tools,
            engine::open_tasks,
            fingers::touch_frame,
            sites::site_place,
            sites::site_mouse,
            sites::site_again,
            sites::site_sign_in,
            sites::site_whole,
            sites::sites_clear,
            windows::restart_server,
            numbers::number_monitors,
            browser::open_folder,
            browser::open_widget,
            closing::closing,
            terminal::terminal,
            terminal::set_terminal,
            login::login_is_off,
            browser::open_startup_apps,
            touch::give_back_touchscreen,
            updater::update_state,
            updater::update_look,
            updater::update_later,
            updater::update_seen,
            updater::update_install,
            rescue::rescue_state,
            rescue::rescue_again,
            rescue::rescue_port,
            rescue::rescue_address,
            rescue::rescue_settings,
            rescue::rescue_reset,
            rescue::rescue_log
        ])
        .setup(move |app| {
            tray::create(app.handle())?;
            let handle = app.handle().clone();
            let quits = handle.clone();
            only.when_asked(
                move || windows::open_studio(&handle, None),
                move || closing::quit(&quits),
            );
            let handle = app.handle().clone();
            updater::keep(&handle);
            let own = handle.clone();
            std::thread::spawn(move || displays::keep(&own));
            let own = handle.clone();
            std::thread::spawn(move || engine::keep(&own));
            let own = handle.clone();
            std::thread::spawn(move || keep::keep(&own));
            std::thread::spawn(move || handle.state::<Keeper>().keep(&handle));
            Ok(())
        })
        .build(context())
        .expect("the app could not start");
    app.run(|app, event| match event {
        // The last window closed: the app and the server go on in the tray, unless the user wants it otherwise. Also for a window on a
        // monitor that isn't there now.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if stays_in_tray(app)
            || app.state::<Engine>().is_coming()
            || app.state::<Displays>().is_needed() =>
        {
            api.prevent_exit();
        }
        // Quit, the end of the session, or an installer that closes the app: the server is not to start it again.
        RunEvent::Exit => {
            sites::end();
            app.state::<Displays>().end();
            app.state::<Places>().write();
            app.state::<Keeper>().stop();
        }
        _ => {}
    });
    ExitCode::SUCCESS
}

fn stays_in_tray(app: &AppHandle) -> bool {
    let (settings, _) = store::settings(app.state::<Keeper>().root(), Duration::ZERO);
    settings.start.and_then(|start| start.tray) != Some(false)
}

/// What `tauri.conf.json` and `capabilities/` say. Any runtime, so the test below has the real ones.
fn context<R: Runtime>() -> tauri::Context<R> {
    tauri::generate_context!()
}

#[test]
fn a_page_only_calls_what_its_window_may() {
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder};
    use tauri::webview::{InvokeRequest, WebviewWindowBuilder};
    // What comes through is only answered.
    let app = mock_builder()
        .register_uri_scheme_protocol(rescue::SCHEME, |_, _| rescue::file(""))
        .invoke_handler(|call| {
            call.resolver.resolve(());
            true
        })
        .build(context())
        .expect("an app");
    let may = |window: &str, page: &str, cmd: &str| {
        let made = app.get_webview_window(window);
        let window = made.unwrap_or_else(|| {
            let new = WebviewWindowBuilder::new(&app, window, tauri::WebviewUrl::default());
            new.build().expect("a window")
        });
        let call = InvokeRequest {
            cmd: cmd.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: page.parse().expect("an address"),
            body: InvokeBody::default(),
            headers: tauri::http::HeaderMap::default(),
            invoke_key: INVOKE_KEY.into(),
        };
        match get_ipc_response(&window, call) {
            Ok(_) => true,
            Err(why) if why.to_string().contains("not allowed") => false,
            Err(why) => panic!("{cmd}: {why}"),
        }
    };
    const PAGE: &str = "http://studio.localhost:3932/studio/";
    const BUTTONS: [&str; 4] = ["minimize", "toggle_maximize", "is_maximized", "close"];
    let buttons = BUTTONS.map(|button| format!("plugin:window|{button}"));
    // Settings has a window of its own already, and Help leads into the studio.
    let opens: [(&str, &[&str]); 8] = [
        ("site_sign_in", &["studio", "settings"]),
        ("site_whole", &["studio", "settings"]),
        ("open_settings", &["studio", "help"]),
        ("open_help", &["studio", "settings"]),
        ("open_widget", &["studio"]),
        ("number_monitors", &["studio"]),
        ("give_back_touchscreen", &["studio", "settings"]),
        ("open_place", &["help", "settings"]),
    ];
    let own = [
        "terminal",
        "set_terminal",
        "login_is_off",
        "open_startup_apps",
        "open_first_start",
        "open_tools",
        "open_tasks",
        "restart_server",
        "open_folder",
        "sites_clear",
    ];
    // Only in the windows that ask first.
    let updates = [
        "update_state",
        "update_look",
        "update_later",
        "update_seen",
        "update_install",
    ];
    for window in ["studio", "settings", "help"] {
        for cmd in updates {
            assert_eq!(may(window, PAGE, cmd), window != "help", "{window} {cmd}");
        }
        assert!(buttons.iter().all(|cmd| may(window, PAGE, cmd)), "{window}");
        assert!(may(window, PAGE, "closing"), "{window}");
        assert_eq!(
            may(window, PAGE, "settings_changed"),
            window != "help",
            "{window}"
        );
        for (cmd, windows) in opens {
            assert_eq!(
                may(window, PAGE, cmd),
                windows.contains(&window),
                "{window} {cmd}"
            );
        }
        for cmd in own {
            assert_eq!(
                may(window, PAGE, cmd),
                window == "settings",
                "{window} {cmd}"
            );
        }
        for cmd in [
            "plugin:window|destroy",
            "plugin:webview|create_webview_window",
            "plugin:event|listen",
            "plugin:updater|check",
            "plugin:updater|download_and_install",
        ] {
            assert!(!may(window, PAGE, cmd), "{window} {cmd}");
        }
    }
    let all = || {
        buttons
            .iter()
            .map(String::as_str)
            .chain(opens.map(|(cmd, _)| cmd))
            .chain(own)
            .chain(updates)
            .chain(["closing", "settings_changed"])
    };
    // A display's page has the server's own address, and anything else is a stranger's.
    for page in [
        "http://127.0.0.1:3932/",
        "http://localhost:3932/",
        "http://192.168.1.20:3932/",
        "https://studio.localhost.example.com/studio/",
        "https://example.com/",
    ] {
        for window in ["studio", "settings", "help"] {
            assert!(all().all(|cmd| !may(window, page, cmd)), "{page}");
        }
    }
    // What the page of a display may.
    let hers = ["touch_frame", "site_place", "site_mouse", "site_again"];
    for window in ["studio", "settings", "help", "rescue"] {
        for page in [PAGE, "http://localhost:3932/", "http://rescue.localhost/"] {
            for cmd in hers {
                assert!(!may(window, page, cmd), "{window} {page} {cmd}");
            }
        }
    }
    // What helps when nothing else is there: only that window's own page, which is in the app.
    const HELPS: &str = "http://rescue.localhost/";
    let helps = [
        "rescue_state",
        "rescue_again",
        "rescue_port",
        "rescue_address",
        "rescue_settings",
        "rescue_reset",
        "rescue_log",
    ];
    for cmd in updates {
        assert!(may("rescue", HELPS, cmd), "{cmd}");
        assert!(!may("rescue", PAGE, cmd), "{cmd}");
    }
    for cmd in helps {
        assert!(may("rescue", HELPS, cmd), "{cmd}");
        for window in ["studio", "settings", "help"] {
            assert!(!may(window, PAGE, cmd), "{window} {cmd}");
            assert!(!may(window, HELPS, cmd), "{window} {cmd}");
        }
        for page in [PAGE, "http://127.0.0.1:3932/", "https://example.com/"] {
            assert!(!may("rescue", page, cmd), "{page} {cmd}");
        }
    }
    for cmd in [
        "restart_server",
        "settings_changed",
        "open_tools",
        "open_tasks",
        "closing",
    ] {
        assert!(!may("rescue", HELPS, cmd), "{cmd}");
    }

    // A display's window can have a stranger's page in it: whatever is in there, and whatever the display is called, it has no command. The
    // display's own page has three, and says its key with each, which a page in a frame doesn't have.
    let engine = [
        "plugin:window|destroy",
        "plugin:window|set_focus",
        "plugin:webview|create_webview_window",
        "plugin:event|listen",
        "plugin:event|emit",
        "plugin:app|version",
        "plugin:path|resolve_directory",
        "plugin:updater|check",
        "plugin:updater|download_and_install",
    ];
    for window in [
        "display-desk",
        "display-studio",
        "display-rescue",
        "number-1",
    ] {
        assert!(displays::is_one(window));
        for page in [
            "http://localhost:3932/",
            "http://127.0.0.1:3932/",
            "http://number.localhost/1",
            "https://example.com/",
            "tauri://localhost/",
            PAGE,
            HELPS,
        ] {
            for cmd in all().chain(helps).chain(engine) {
                assert!(!may(window, page, cmd), "{window} {page} {cmd}");
            }
            let is_own = window != "number-1" && page == "http://localhost:3932/";
            for cmd in hers {
                assert_eq!(may(window, page, cmd), is_own, "{window} {page} {cmd}");
            }
        }
    }
}
