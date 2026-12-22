use super::*;

#[derive(Default)]
pub(super) struct Live {
    pub streaming: Option<bool>,
    pub recording: Option<bool>,
    stream_start: Option<i64>,
    record_start: Option<i64>,
    scenes: Value,
    pub muted: Value,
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
                if let (Some(time), Some(bytes)) = (
                    data["outputDuration"].as_u64(),
                    data["outputBytes"].as_u64(),
                ) && let Some((t, b)) = self.previous.replace((time, bytes))
                    && time > t
                    && bytes >= b
                {
                    self.bitrate = finite((bytes - b) as f64 * 8000.0 / (time - t) as f64);
                }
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
            Some("GetRecordStatus") => self.output(false, data),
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
                        .collect(),
                );
            }
            _ => {}
        }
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
    pub fn publish(&self, ctx: &Context, connected: bool) {
        let (state, since) = match (self.streaming, self.recording) {
            (Some(true), _) => ("live", self.stream_start),
            (_, Some(true)) => ("recording", self.record_start),
            _ => ("off", None),
        };
        ctx.publish(vec![
            Reading::new("obs.connected", connected),
            Reading::new("obs.streaming", self.streaming),
            Reading::new("obs.recording", self.recording),
            Reading::new("obs.state", state),
            Reading::new("obs.since", since),
            Reading::new("obs.recording-since", self.record_start),
            Reading::new("obs.scenes", self.scenes.clone()),
            Reading::new("obs.muted", self.muted.clone()),
            Reading::new("obs.fps", self.fps.clone()),
            Reading::new("obs.bitrate", self.bitrate.clone()),
            Reading::new("obs.dropped", self.dropped.clone()),
        ]);
    }
}
