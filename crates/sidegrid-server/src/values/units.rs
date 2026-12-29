//! How numbers and times are written: what the user chose, and what Windows has where that is left to it.
use crate::pc::locale;
use serde_json::{Value, json};

/// As `WireUnits`. `setting` gives what `units` has under a name in settings.json.
pub fn units(setting: impl Fn(&str) -> Option<Value>) -> Value {
    // "windows" is the same as leaving it out.
    let chosen = |key: &str| setting(key).filter(|value| value != "windows");
    let clock = if locale::has_24_hours() { "24" } else { "12" };
    json!({
        "temperature": chosen("temperature").unwrap_or("C".into()),
        "wind": chosen("wind").unwrap_or("m/s".into()),
        "network": chosen("network").unwrap_or("B/s".into()),
        "clock": chosen("clock").unwrap_or(clock.into()),
        "showSeconds": chosen("showSeconds").unwrap_or(true.into()),
        "date": chosen("date").unwrap_or_else(|| locale::language().into()),
        "language": locale::language(),
    })
}
