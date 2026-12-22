//! Wave Link's JSON-RPC frames, built and read without any connection: the requests, what an incoming frame is, and the channels
//! and mixes as rows. Levels are whole percents with their dB beside them.
use crate::scale;
use serde_json::{Value, json};

/// A channel or a mix as the page lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: String,
    pub name: String,
    pub level: u8,
    /// Only when Wave Link says.
    pub muted: Option<bool>,
    pub db: Option<f64>,
    /// The names of the apps that play on a channel, joined.
    pub apps: String,
}

/// What a frame from Wave Link is.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    Response {
        id: u64,
        result: Result<Value, String>,
    },
    /// Something changed in the channels or the mixes: they are read again.
    Changed,
    /// The meters of channels and mixes: id, left and right, each 0 to 1.
    Meters(Vec<(String, f64, f64)>),
    Other,
}

pub fn request(id: u64, method: &str, params: Option<Value>) -> String {
    let mut frame = json!({ "jsonrpc": "2.0", "method": method, "id": id });
    if let Some(params) = params {
        frame["params"] = params;
    }
    frame.to_string()
}

/// Wave Link sends the meters of channels unasked, and those of mixes only on request.
pub fn mix_meter(mix: &str, on: bool) -> Value {
    json!({ "levelMeterChanged": { "type": "mix", "id": mix, "isEnabled": on } })
}

/// Whether a frame is a meter notification. Only its `method` and `id` are read, and nothing of the rest: meters come about 20
/// times a second, and with no page looking they are all thrown away.
pub fn is_meter(text: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Head<'a> {
        #[serde(borrow)]
        method: Option<std::borrow::Cow<'a, str>>,
        id: Option<serde::de::IgnoredAny>,
    }
    serde_json::from_str::<Head>(text)
        .is_ok_and(|h| h.id.is_none() && h.method.as_deref() == Some("levelMeterChanged"))
}

pub fn classify(text: &str) -> Incoming {
    let Ok(frame) = serde_json::from_str::<Value>(text) else {
        return Incoming::Other;
    };
    if let Some(method) = frame.get("method").and_then(Value::as_str) {
        return match method {
            "levelMeterChanged" => {
                Incoming::Meters(frame.get("params").map(meters).unwrap_or_default())
            }
            "channelsChanged" | "channelChanged" | "mixesChanged" | "mixChanged" => {
                Incoming::Changed
            }
            _ => Incoming::Other,
        };
    }
    let Some(id) = frame.get("id").and_then(Value::as_u64) else {
        return Incoming::Other;
    };
    let result = match frame.get("error") {
        Some(error) if !error.is_null() => Err(error
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("error")
            .to_string()),
        _ => Ok(frame.get("result").cloned().unwrap_or(Value::Null)),
    };
    Incoming::Response { id, result }
}

fn meters(params: &Value) -> Vec<(String, f64, f64)> {
    let side = |m: &Value, key: &str| {
        m.get(key)
            .and_then(Value::as_f64)
            .map_or(0.0, |v| v.clamp(0.0, 1.0))
    };
    ["channels", "mixes"]
        .iter()
        .flat_map(|group| list(params, group))
        .filter_map(|m| {
            let id = text(m, "id");
            (!id.is_empty()).then(|| {
                (
                    id,
                    side(m, "levelLeftPercentage"),
                    side(m, "levelRightPercentage"),
                )
            })
        })
        .collect()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn row(v: &Value, db: fn(f64) -> Option<f64>) -> Option<Row> {
    let id = text(v, "id");
    let level = v.get("level").and_then(Value::as_f64).unwrap_or(0.0);
    (!id.is_empty()).then(|| Row {
        id,
        name: text(v, "name"),
        level: (level * 100.0).round().clamp(0.0, 100.0) as u8,
        muted: v.get("isMuted").and_then(Value::as_bool),
        db: db(level),
        apps: list(v, "apps")
            .iter()
            .map(|a| text(a, "name"))
            .filter(|n| !n.is_empty())
            .collect::<Vec<_>>()
            .join(", "),
    })
}

/// The first row of each id, so that a repeated one does not make the whole list unfit.
fn rows(items: &[Value], db: fn(f64) -> Option<f64>) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for item in items {
        if let Some(row) = row(item, db)
            && !rows.iter().any(|r| r.id == row.id)
        {
            rows.push(row);
        }
    }
    rows
}

/// The channels in a `getChannels` result; None when the answer is not a list of channels.
pub fn channels_of(result: &Value) -> Option<Vec<Row>> {
    result.get("channels")?.as_array()?;
    Some(rows(list(result, "channels"), scale::channel_fader_db))
}

/// The mixes in a `getMixes` result; None when the answer is not a list of mixes.
pub fn mixes_of(result: &Value) -> Option<Vec<Row>> {
    result.get("mixes")?.as_array()?;
    Some(rows(list(result, "mixes"), scale::mix_master_db))
}

/// The request that changes something of a channel or a mix.
fn set(id: u64, row: &str, is_mix: bool, key: &str, value: Value) -> String {
    let method = if is_mix { "setMix" } else { "setChannel" };
    request(id, method, Some(json!({ "id": row, key: value })))
}

pub fn set_level(id: u64, row: &str, is_mix: bool, level: u8) -> String {
    set(id, row, is_mix, "level", (f64::from(level) / 100.0).into())
}

pub fn set_mute(id: u64, row: &str, is_mix: bool, muted: bool) -> String {
    set(id, row, is_mix, "isMuted", muted.into())
}
