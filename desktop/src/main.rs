//! The desktop app: it starts the server and keeps it running, and shows the studio from it. It stays in the tray.
// No console window beside the app in a release build.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod browser;
mod closing;
mod engine;
mod fault;
mod login;
mod one;
mod places;
mod quit;
mod rescue;
mod running;
mod server;
mod tray;
mod windows;

use closing::Closing;
use engine::Engine;
use places::Places;
use rescue::Rescue;
use server::Keeper;
use sidegrid_server::pc::session;
use sidegrid_server::{folder, log, store};
use std::process::ExitCode;
use std::time::Duration;
use tauri::{AppHandle, Manager, RunEvent, Runtime};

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

    let places = Places::read(root.clone());
    // Only the tray then. A second start still opens it.
    let (settings, _) = store::settings(&root, Duration::ZERO);
    let opens = settings.start.and_then(|start| start.open) != Some(false);
    let keeper = Keeper::new(root, dev, !hidden && opens);
    let app = tauri::Builder::default()
        .manage(keeper)
        .manage(places)
        .manage(Closing::default())
        .manage(Engine::default())
        .manage(Rescue::default())
        .manage(windows::Making::default())
        .register_uri_scheme_protocol(rescue::SCHEME, |_, asked| rescue::file(asked.uri().path()))
        .invoke_handler(tauri::generate_handler![
            windows::open_settings,
            windows::open_help,
            windows::open_place,
            windows::open_first_start,
            windows::settings_changed,
            windows::open_tools,
            windows::restart_server,
            browser::open_folder,
            browser::open_widget,
            closing::closing,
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
            std::thread::spawn(move || handle.state::<Keeper>().keep(&handle));
            Ok(())
        })
        .build(context())
        .expect("the app could not start");
    app.run(|app, event| match event {
        // The last window closed: the app and the server go on in the tray, unless the user wants it otherwise.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if stays_in_tray(app) || app.state::<Engine>().is_coming() => api.prevent_exit(),
        // Quit, the end of the session, or an installer that closes the app: the server is not to start it again.
        RunEvent::Exit => {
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
    let opens: [(&str, &[&str]); 4] = [
        ("open_settings", &["studio", "help"]),
        ("open_help", &["studio", "settings"]),
        ("open_widget", &["studio"]),
        ("open_place", &["help"]),
    ];
    let own = [
        "open_first_start",
        "open_tools",
        "restart_server",
        "open_folder",
    ];
    for window in ["studio", "settings", "help"] {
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
    assert!(all().all(|cmd| !may("display", PAGE, cmd)));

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
        "closing",
    ] {
        assert!(!may("rescue", HELPS, cmd), "{cmd}");
    }
}
