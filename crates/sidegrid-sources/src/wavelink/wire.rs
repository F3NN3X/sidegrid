//! Wave Link's JSON-RPC frames, built and read without any connection: the requests, what an incoming frame is, and the channels,
//! mixes and inputs as rows. Levels are whole percents with their dB beside them.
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
    /// How much of a channel goes to each mix.
    pub sends: Vec<Send>,
}

impl Row {
    /// Whether this is what it goes by, or one of its sends.
    pub fn is_of(&self, key: &str) -> bool {
        let mut sends = self.sends.iter();
        self.id == key || sends.any(|send| key_of_send(&self.id, &send.mix) == key)
    }
}

/// A channel in one mix, which has a level and a mute of its own there.
#[derive(Debug, Clone, PartialEq)]
pub struct Send {
    pub mix: String,
    /// None when Wave Link doesn't say it.
    pub level: Option<u8>,
    pub muted: Option<bool>,
    pub db: Option<f64>,
}

/// What a channel in one mix goes by here.
pub fn key_of_send(channel: &str, mix: &str) -> String {
    format!("{mix}/{channel}")
}

/// A microphone, or another input of a device.
#[derive(Debug, Clone, PartialEq)]
pub struct Input {
    pub id: String,
    /// The device it is of, which a change has to name too.
    pub device: String,
    pub name: String,
    /// Only when Wave Link says.
    pub muted: Option<bool>,
    /// 0 to 100, from the least to the most it can have, and in dB when Wave Link has a table for that.
    pub gain: Option<u8>,
    pub db: Option<f64>,
}

/// What an input goes by here. Wave Link calls the channel of a microphone the same, and the two are never taken for each other.
pub fn key_of_input(id: &str) -> String {
    format!("input {id}")
}

/// What a frame from Wave Link is.
#[derive(Debug, PartialEq)]
pub enum Incoming {
    Response {
        id: u64,
        result: Result<Value, String>,
    },
    /// Something changed in the channels, the mixes or the inputs: they are read again.
    Changed,
    /// The meters of channels, mixes and inputs: id, left and right, each 0 to 1.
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
            "channelsChanged"
            | "channelChanged"
            | "mixesChanged"
            | "mixChanged"
            | "inputDevicesChanged"
            | "inputDeviceChanged" => Incoming::Changed,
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
    // An input is named by its `subId`, and by its device's id when it has none.
    let input = |m: &Value| {
        let ids = ["subId", "id"].map(|key| text(m, key));
        ids.into_iter()
            .find(|id| !id.is_empty())
            .unwrap_or_default()
    };
    let all = ["channels", "mixes"].iter();
    let all = all.flat_map(|group| list(params, group).iter().map(|m| (m, text(m, "id"))));
    let inputs = list(params, "inputDevices").iter();
    let inputs = inputs
        .map(|m| (m, input(m)))
        .filter(|(_, id)| !id.is_empty());
    all.chain(inputs.map(|(m, id)| (m, key_of_input(&id))))
        .filter_map(|(m, id)| {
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
        sends: sends(v),
    })
}

fn sends(channel: &Value) -> Vec<Send> {
    let one = |v: &Value| {
        let (mix, level) = (text(v, "id"), v.get("level").and_then(Value::as_f64));
        (!mix.is_empty()).then(|| Send {
            mix,
            level: level.map(|l| (l * 100.0).round().clamp(0.0, 100.0) as u8),
            muted: v.get("isMuted").and_then(Value::as_bool),
            db: level.and_then(scale::mix_send_db),
        })
    };
    let mut all: Vec<Send> = Vec::new();
    for send in list(channel, "mixes").iter().filter_map(one) {
        if !all.iter().any(|s| s.mix == send.mix) {
            all.push(send);
        }
    }
    all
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

/// The inputs of all devices in a `getInputDevices` result; None when the answer is not a list of devices. One of a device that has
/// more goes by both names.
pub fn inputs_of(result: &Value) -> Option<Vec<Input>> {
    result.get("inputDevices")?.as_array()?;
    let mut all: Vec<Input> = Vec::new();
    for device in list(result, "inputDevices") {
        let (of, title) = (text(device, "id"), text(device, "name"));
        let inputs = list(device, "inputs");
        for input in inputs {
            let (id, own) = (text(input, "id"), text(input, "name"));
            if of.is_empty() || id.is_empty() || all.iter().any(|i| i.id == id) {
                continue;
            }
            let gain = input.pointer("/gain/value").and_then(Value::as_f64);
            let table = input.pointer("/gain/lookUpTable");
            let pairs = table.and_then(Value::as_array).into_iter().flatten();
            let pairs: Vec<(f64, f64)> = pairs
                .filter_map(|pair| Some((pair.get(0)?.as_f64()?, pair.get(1)?.as_f64()?)))
                .collect();
            all.push(Input {
                id,
                device: of.clone(),
                name: match (own.is_empty(), inputs.len() > 1 && own != title) {
                    (true, _) => title.clone(),
                    (_, true) => format!("{title}, {own}"),
                    _ => own,
                },
                muted: input.get("isMuted").and_then(Value::as_bool),
                gain: gain.map(|g| (g * 100.0).round().clamp(0.0, 100.0) as u8),
                db: gain.and_then(|g| scale::gain_db(g, &pairs)),
            });
        }
    }
    Some(all)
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

/// The request that changes something of a channel in one mix, and nothing of it in the others.
fn set_send(id: u64, channel: &str, mix: &str, key: &str, value: Value) -> String {
    let mixes = json!([{ "id": mix, key: value }]);
    request(
        id,
        "setChannel",
        Some(json!({ "id": channel, "mixes": mixes })),
    )
}

pub fn set_send_level(id: u64, channel: &str, mix: &str, level: u8) -> String {
    set_send(id, channel, mix, "level", (f64::from(level) / 100.0).into())
}

pub fn mute_send(id: u64, channel: &str, mix: &str, muted: bool) -> String {
    set_send(id, channel, mix, "isMuted", muted.into())
}

/// The request that changes something of an input, as Elgato's own plugin sends it.
fn set_input(id: u64, input: &Input, key: &str, value: Value) -> String {
    let inputs = json!([{ "id": input.id, key: value }]);
    let params = json!({ "id": input.device, "inputs": inputs });
    request(id, "setInputDevice", Some(params))
}

pub fn set_gain(id: u64, input: &Input, gain: u8) -> String {
    let gain = json!({ "value": f64::from(gain) / 100.0 });
    set_input(id, input, "gain", gain)
}

pub fn mute_input(id: u64, input: &Input, muted: bool) -> String {
    set_input(id, input, "isMuted", muted.into())
}
