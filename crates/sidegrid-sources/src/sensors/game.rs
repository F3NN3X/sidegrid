//! `game.*` and the display's refresh rate, from the frame-rate plugin that Rust Panel and InfoPanel bring.
use super::units::Said;
use super::wire::Sensor;
use crate::reading::Reading;
use serde_json::Value;

/// The plugins in the order they are believed, by the word in their key.
const PLUGINS: [&str; 2] = ["rustpanel", "infopanel"];

pub fn readings(sensors: &[Sensor], said: &Said) -> Vec<Reading> {
    let Some(prefix) = prefix(sensors) else {
        return [
            "game.running",
            "game.name",
            "game.fps",
            "game.low",
            "game.worst",
            "game.frametime",
            "game.limit",
            "game.why",
            "display.hz",
        ]
        .into_iter()
        .map(Reading::empty)
        .collect();
    };
    let find = |name: &str| sensors.iter().find(|s| s.key == format!("{prefix}{name}"));
    // A number of another unit than its value is declared in is empty, and its unit is said once.
    let get = |name: &str, dimension: &str| {
        find(name).filter(|s| {
            let fits = s.dimension() == Some(dimension);
            if !fits {
                said.add(&s.unit);
            }
            fits
        })
    };
    let number = |name: &str, dimension: &str| get(name, dimension).and_then(Sensor::base);
    let text = |name: &str| {
        find(name)
            .and_then(|s| s.text.clone())
            .filter(|t| !t.trim().is_empty() && t != "-")
    };
    let fps = number("fps", "fps");
    let running = fps.is_some();
    let limit = text("gpu-limit").filter(|_| running);
    let mut out = vec![
        Reading::new("game.running", running),
        text("window-title").filter(|_| running).map_or_else(
            || Reading::empty("game.name"),
            |t| Reading::new("game.name", t),
        ),
        fps.map_or_else(
            || Reading::empty("game.fps"),
            |v| Reading::number("game.fps", v),
        ),
        number("fps-low-1", "fps").map_or_else(
            || Reading::empty("game.low"),
            |v| Reading::number("game.low", v),
        ),
        number("fps-low-0.1", "fps").map_or_else(
            || Reading::empty("game.worst"),
            |v| Reading::number("game.worst", v),
        ),
        // The frame time stays in milliseconds, as its value declares.
        get("frametime", "s")
            .and_then(|s| s.number)
            .filter(|ms| *ms > 0.0)
            .map_or_else(
                || Reading::empty("game.frametime"),
                |v| Reading::number("game.frametime", v),
            ),
        Reading::new(
            "game.limit",
            if running {
                limit
                    .as_deref()
                    .map_or(Value::Null, |t| limit_word(t).into())
            } else {
                Value::Null
            },
        ),
        limit.map_or_else(
            || Reading::empty("game.why"),
            |t| Reading::new("game.why", t),
        ),
    ];
    out.push(number("refresh-rate", "Hz").map_or_else(
        || Reading::empty("display.hz"),
        |v| Reading::number("display.hz", v),
    ));
    out
}

/// The plugin's key up to and with its last dot, such as `plugins.Acme.FPS.fps.`.
fn prefix(sensors: &[Sensor]) -> Option<String> {
    let found: Vec<&str> = sensors
        .iter()
        .filter(|s| s.unit.eq_ignore_ascii_case("fps"))
        .filter_map(|s| {
            s.key
                .strip_suffix("fps")
                .filter(|p| p.to_ascii_lowercase().ends_with(".fps."))
        })
        .collect();
    PLUGINS
        .iter()
        .find_map(|word| found.iter().find(|p| p.to_ascii_lowercase().contains(word)))
        .or(found.first())
        .map(|p| (*p).to_string())
}

/// What the plugin says holds the game back, as one of the words `game.limit` has.
fn limit_word(text: &str) -> &'static str {
    let text = text.to_ascii_lowercase();
    match () {
        () if text.contains("gpu") || text.contains("graphics") => "gpu",
        () if text.contains("cpu") || text.contains("processor") => "cpu",
        () if text.contains("memory") || text.contains("vram") => "memory",
        () if text.contains("therm") || text.contains("heat") || text.contains("temp") => "heat",
        () if text.contains("power") || text.contains("volt") => "power",
        () => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sensor(key: &str, unit: &str, number: Option<f64>, text: Option<&str>) -> Sensor {
        Sensor {
            key: format!("plugins.Acme.FPS.fps.{key}"),
            name: key.into(),
            number,
            text: text.map(str::to_string),
            unit: unit.into(),
        }
    }

    #[test]
    fn a_game_that_is_running_is_named_and_its_limit_is_a_word() {
        let sensors = [
            sensor("fps", "FPS", Some(144.0), None),
            sensor("frametime", "ms", Some(6.9), None),
            sensor("window-title", "", None, Some("Some Game")),
            sensor("gpu-limit", "", None, Some("GPU bound")),
        ];
        let by_name: std::collections::BTreeMap<_, _> = readings(&sensors, &Said::default())
            .into_iter()
            .map(|r| (r.name, r.value))
            .collect();
        assert_eq!(by_name["game.running"], json!(true));
        assert_eq!(by_name["game.name"], json!("Some Game"));
        assert_eq!(by_name["game.limit"], json!("gpu"));
        assert_eq!(by_name["game.frametime"], json!(6.9));
    }
}
