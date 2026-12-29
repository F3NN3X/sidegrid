//! What the sensor API answers: one flat list of readings, each with a unit, a name and either a number or a text.
use super::units::{Scale, scale};
use serde_json::Value;

/// The largest answer that is read. The whole list of a full PC is about a quarter of a megabyte, and the main source can be another PC.
pub const LARGEST: usize = 4 * 1024 * 1024;
/// An answer larger than this is parsed on a thread of its own, so that the others are not held up.
pub const PARSED_APART: usize = 256 * 1024;
/// More readings than this are not taken.
pub const MOST: usize = 5000;

#[derive(Debug, Clone, PartialEq)]
pub struct Sensor {
    pub key: String,
    pub name: String,
    /// None for a text, and for a number that cannot be read.
    pub number: Option<f64>,
    pub text: Option<String>,
    /// As the API writes it.
    pub unit: String,
}

#[derive(Debug, Default)]
pub struct Answer {
    pub sensors: Vec<Sensor>,
    /// The numbers in the first column of each table, by its key: the frame times of a game. None in one that is empty now.
    pub tables: Vec<(String, Vec<f64>)>,
    /// Readings that are neither a number nor a text, such as an empty entry.
    pub skipped: usize,
    /// Readings past the most that are taken.
    pub cut: usize,
    /// What else is worth saying of them.
    pub notes: Vec<&'static str>,
}

/// The numbers in the first column of a table, which come as text, some with their unit and some with a comma.
fn column(table: &Value) -> Vec<f64> {
    let number = |row: &Value| {
        let cell = &row[0];
        let text = || Some(cell.as_str()?.split_whitespace().next()?.replace(',', "."));
        let number = cell.as_f64().or_else(|| text()?.parse().ok());
        number.filter(|n| n.is_finite() && *n > 0.0)
    };
    let rows = table["rows"].as_array().into_iter().flatten();
    rows.take(MOST).filter_map(number).collect()
}

/// Whether a key is the memory of a graphics card, which comes without a unit and in megabytes (widgets.md).
fn graphics_memory(key: &str) -> bool {
    let own = key.contains("_gpu_memory_") || key.contains("_d3d_");
    own && ["_memory_used", "_memory_total", "_memory_free"]
        .iter()
        .any(|t| key.ends_with(t))
}

pub fn parse(body: &[u8]) -> Result<Answer, String> {
    let json: Value = serde_json::from_slice(body)
        .map_err(|e| format!("it is not JSON at line {} column {}", e.line(), e.column()))?;
    let sensors = json
        .get("sensors")
        .and_then(Value::as_object)
        .ok_or("the answer has no sensors")?;
    let mut answer = Answer::default();
    for (key, sensor) in sensors {
        if let Some(table) = sensor.get("table").filter(|table| table.is_object()) {
            answer.tables.push((key.clone(), column(table)));
        }
        let number = sensor.get("value").and_then(Value::as_f64);
        let text = sensor
            .get("text")
            .and_then(Value::as_str)
            .map(str::to_string);
        // A value that is there and is no number makes this one reading empty, and no other.
        let broken = sensor.get("value").is_some_and(|v| !v.is_null());
        if number.is_none() && text.is_none() && !broken {
            answer.skipped += 1;
            continue;
        }
        if answer.sensors.len() >= MOST {
            answer.cut += 1;
            continue;
        }
        let mut unit = sensor
            .get("unit")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if unit.is_empty() && number.is_some() && graphics_memory(key) {
            unit = "MB".into();
        }
        let name = sensor
            .get("name")
            .and_then(Value::as_str)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or(key);
        answer.sensors.push(Sensor {
            key: key.clone(),
            name: name.to_string(),
            number,
            text,
            unit,
        });
    }
    Ok(answer)
}

impl Sensor {
    pub fn scale(&self) -> Option<Scale> {
        scale(&self.unit)
    }

    /// The base unit that its unit is of: "" for a count, None when nobody here knows the unit.
    pub fn dimension(&self) -> Option<&'static str> {
        self.scale().map(|s| s.unit.unwrap_or(""))
    }

    /// The number in its base unit. A unit that is not known leaves it as it came.
    pub fn base(&self) -> Option<f64> {
        let number = self.number?;
        match self.scale() {
            Some(s) if s.zero_is_empty && number == 0.0 => None,
            Some(s) => Some(number * s.times),
            None => Some(number),
        }
    }

    /// The same, where 0 means that the sensor could not be read.
    pub fn live(&self) -> Option<f64> {
        self.base().filter(|n| *n != 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_number_that_cannot_be_read_is_one_empty_reading_and_too_many_readings_are_cut() {
        let mut sensors = serde_json::Map::new();
        sensors.insert(
            "libre.a".into(),
            json!({ "value": "not a number", "unit": "%" }),
        );
        for n in 0..MOST + 10 {
            sensors.insert(format!("libre.x{n:05}"), json!({ "value": 1, "unit": "%" }));
        }
        let answer = parse(json!({ "sensors": sensors }).to_string().as_bytes()).expect("parsed");
        assert_eq!(answer.sensors.len(), MOST);
        assert_eq!(answer.cut, 11);
        let broken = answer
            .sensors
            .iter()
            .find(|s| s.key == "libre.a")
            .expect("kept");
        assert_eq!((broken.number, broken.text.as_deref()), (None, None));
    }
}
