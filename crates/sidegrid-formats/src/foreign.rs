//! What a package can't bring along, however its files say it. A game's id is no secret, as that of a program on the user's list is: it is
//! the same on every PC. So only the widgets of Sidegrid and what the user made start one, and a package can have those on its screens.
use serde_json::Value;

/// The command that starts a game.
pub(crate) const START_GAME: &str = "games.start";

/// Takes every action that starts a game out of a file of a package. A command that isn't in the file can't be sent by its script either.
pub(crate) fn take_starts(value: &mut Value) {
    match value {
        Value::Array(all) => {
            all.retain(|one| !is_start(one));
            all.iter_mut().for_each(take_starts);
        }
        Value::Object(map) => {
            if map.get("do").is_some_and(|name| name == START_GAME) {
                map.remove("do");
                map.remove("with");
            }
            map.retain(|_, one| {
                if is_start(one) {
                    return false;
                }
                let is_empty = |one: &Value| one.as_array().is_some_and(Vec::is_empty);
                let was_empty = is_empty(one);
                take_starts(one);
                was_empty || !is_empty(one)
            });
        }
        _ => {}
    }
}

/// An action by itself. An element that sends a command has more to it, and stays.
fn is_start(value: &Value) -> bool {
    let Some(action) = value.as_object() else {
        return false;
    };
    let is_action = action.keys().all(|key| key == "do" || key == "with");
    is_action && action.get("do").is_some_and(|name| name == START_GAME)
}

#[test]
fn nothing_of_it_starts_a_game_and_the_rest_stays() {
    use serde_json::json;
    let start = json!({ "do": START_GAME, "with": { "game": "steam-10" } });
    let mut doc = json!({
        "tap": start, "hold": [{ "page": "a" }, start], "swipe": [start], "none": [],
        "view": { "row": [
            { "button": "Lights", "tap": start }, { "toggle": "a", "do": START_GAME, "with": { "game": "{item.id}" } },
            { "keys": [{ "title": "One", "tap": { "do": "timer.stop" } }] }
        ] },
        "settings": [{ "type": "action", "default": [start] }]
    });
    take_starts(&mut doc);
    let left = json!({
        "hold": [{ "page": "a" }], "none": [],
        "view": { "row": [
            { "button": "Lights" }, { "toggle": "a" }, { "keys": [{ "title": "One", "tap": { "do": "timer.stop" } }] }
        ] },
        "settings": [{ "type": "action" }]
    });
    assert_eq!(doc, left);
}
