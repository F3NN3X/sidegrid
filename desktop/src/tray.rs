//! The icon by the clock: the app is here also when no window is open.
use crate::studio;
use tauri::AppHandle;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

const ID: &str = "main";
/// Windows shows no more of it.
const LONGEST: usize = 127;

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id, text, on| MenuItem::with_id(app, id, text, on, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("open", "Open", true)?,
            &item("displays", "Displays", false)?,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "Quit", true)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip(&app.package_info().name)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => away_from_the_menu(app, studio::open),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                away_from_the_menu(tray.app_handle(), studio::open);
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// A window cannot be made while the menu's own event is being handled.
fn away_from_the_menu(app: &AppHandle, work: fn(&AppHandle)) {
    let app = app.clone();
    std::thread::spawn(move || work(&app));
}

/// What it says when the mouse is on it: the name, and what is wrong when something is.
pub fn say(app: &AppHandle, wrong: Option<&str>) {
    let name = &app.package_info().name;
    let text = wrong.map_or_else(|| name.clone(), |wrong| format!("{name}: {wrong}"));
    let text: String = text.chars().take(LONGEST).collect();
    if let Some(tray) = app.tray_by_id(ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}
