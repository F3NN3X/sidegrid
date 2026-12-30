use super::*;
use crate::onair::MOST_SCENES;

#[derive(Default)]
pub(super) struct Live {
    pub streaming: Option<bool>,
    pub recording: Option<bool>,
    stream_start: Option<i64>,
    record_start: Option<i64>,
    scenes: Value,
    pub muted: Value,
    /// Whether the replay buffer runs; null where OBS has none.
    pub buffer: Value,
    pub paused: Value,
    /// The loudest the microphone has been since the last reading went out, 0-100.
    pub level: Option<f64>,
    /// The loudest since the last second. Only the tick makes it the level, or each answer of OBS would wipe that.
    pub heard: Option<f64>,
    pub fps: Value,
    bitrate: Value,
    dropped: Value,
    previous: Option<(u64, u64)>,
}

impl Live {
    pub fn active(&self) -> bool {
        self.streaming == Some(true) || self.recording == Some(true)
    }
    pub fn clear_speed(&mut self) {
        self.previous = None;
        self.bitrate = Value::Null;
        self.dropped = Value::Null;
    }
    pub fn output(&mut self, stream: bool, data: &Value) {
        let active = data["outputActive"].as_bool();
        let start = if stream {
            self.streaming = active;
            if active != Some(true) {
                self.clear_speed();
            }
            &mut self.stream_start
        } else {
            self.recording = active;
            &mut self.record_start
        };
        if active != Some(true) {
            *start = None;
        } else if start.is_none()
            && let Some(duration) = data["outputDuration"].as_i64()
        {
            *start = jiff::Timestamp::now()
                .as_millisecond()
                .checked_sub(duration);
        }
        if !stream && active != Some(true) {
            self.paused = Value::Null;
        }
        if !self.active() {
            self.fps = Value::Null;
        }
    }
    pub fn reply(&mut self, d: &Value) {
        let data = &d["responseData"];
        match d["requestId"].as_str() {
            Some("GetStreamStatus") => {
                self.output(true, data);
                if self.streaming != Some(true) {
                    return;
                }
                let time = data["outputDuration"].as_u64();
                let now = time.zip(data["outputBytes"].as_u64());
                let before = std::mem::replace(&mut self.previous, now);
                self.bitrate = match (before, now) {
                    (Some((t, b)), Some((time, bytes))) if time > t && bytes >= b => {
                        finite((bytes - b) as f64 * 8000.0 / (time - t) as f64)
                    }
                    // The same moment told twice.
                    (Some((t, b)), Some((time, bytes))) if time == t && bytes >= b => {
                        self.bitrate.take()
                    }
                    // The counters began anew, or there are none.
                    _ => Value::Null,
                };
                self.dropped = match (
                    data["outputSkippedFrames"].as_f64(),
                    data["outputTotalFrames"].as_f64(),
                ) {
                    (Some(lost), Some(total)) if total > 0.0 => {
                        finite((100.0 * lost / total).clamp(0.0, 100.0))
                    }
                    _ => Value::Null,
                };
            }
            Some("GetRecordStatus") => {
                self.output(false, data);
                if self.recording == Some(true) {
                    self.paused = data["outputPaused"].clone();
                }
            }
            Some("GetReplayBufferStatus") => self.buffer = data["outputActive"].clone(),
            Some("GetInputMute") => self.muted = data["inputMuted"].clone(),
            Some("GetStats") if self.active() => self.fps = data["activeFps"].clone(),
            Some("GetSceneList") => {
                let current = &data["currentProgramSceneName"];
                self.scenes = Value::Array(
                    data["scenes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .rev()
                        .filter_map(|scene| {
                            let name = scene["sceneName"].as_str()?;
                            let id = scene["sceneUuid"].as_str().unwrap_or(name);
                            let state = if current == name { "on" } else { "off" };
                            Some(json!({"id":id,"name":name,"state":state}))
                        })
                        .take(MOST_SCENES)
                        .collect(),
                );
            }
            _ => {}
        }
    }
    /// A meter reading of `input`: per channel [magnitude, peak, input peak], 0-1, taken as dB from -60 to 0.
    /// Without one of this input there is no level, which is something else than silence.
    pub fn meter(&mut self, inputs: &Value, input: &str) {
        let peak = inputs
            .as_array()
            .into_iter()
            .flatten()
            .filter(|row| row["inputName"].as_str() == Some(input))
            .flat_map(|row| row["inputLevelsMul"].as_array().into_iter().flatten())
            .filter_map(|channel| channel[1].as_f64())
            .reduce(f64::max);
        let Some(peak) = peak else { return };
        let level = ((20.0 * peak.log10() + 60.0) / 60.0 * 100.0).clamp(0.0, 100.0);
        self.heard = Some(self.heard.unwrap_or(0.0).max(level.round()));
    }
    pub fn scene(&self, target: &str) -> Option<Value> {
        let scenes = self.scenes.as_array()?;
        let row = scenes
            .iter()
            .find(|s| s["id"] == target)
            .or_else(|| scenes.iter().find(|s| s["name"] == target))?;
        Some(if row["id"] == row["name"] {
            json!({"sceneName":row["name"]})
        } else {
            json!({"sceneUuid":row["id"]})
        })
    }
    pub fn readings(&self, connected: bool) -> Vec<Reading> {
        let (state, since) = match (self.streaming, self.recording) {
            (Some(true), _) => ("live", self.stream_start),
            (_, Some(true)) => ("recording", self.record_start),
            _ => ("off", None),
        };
        vec![
            Reading::new("obs.connected", connected),
            Reading::new("obs.streaming", self.streaming),
            Reading::new("obs.recording", self.recording),
            Reading::new("obs.state", state),
            Reading::new("obs.since", since),
            Reading::new("obs.recording-since", self.record_start),
            Reading::new("obs.scenes", self.scenes.clone()),
            Reading::new("obs.muted", self.muted.clone()),
            Reading::new("obs.buffer", self.buffer.clone()),
            Reading::new("obs.paused", self.paused.clone()),
            Reading::new("obs.level", self.level),
            Reading::new("obs.fps", self.fps.clone()),
            Reading::new("obs.bitrate", self.bitrate.clone()),
            Reading::new("obs.dropped", self.dropped.clone()),
        ]
    }
}
