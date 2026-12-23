//! What a remote hears of the values it asked for: each of them once, and then those that are others. Whether it may have one is looked at
//! each time and together with what is held, so one that turns private is gone from the next message on, and one that was private
//! when it was read isn't told because it is open now.
use crate::values::Values;
use crate::values::pattern::Asked;
use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// The version in which each was told, or 0 when it was told that there is none.
#[derive(Default)]
pub struct Reading(HashMap<String, u64>);

impl Reading {
    /// What there is to tell, as `WireControlNow`. One that isn't there, one that is private and one that is empty all are null: nothing
    /// tells them apart. `reads`: whether this remote may read values at all.
    pub fn next(&mut self, values: &Values, asked: &Asked, reads: bool) -> Option<Value> {
        let mut new = Map::new();
        values.look(|held, _, _| {
            for name in asked.names() {
                let may = reads && values.is_for_remotes(name);
                let slot = may.then(|| held.find(name)).flatten();
                let slot = slot.filter(|slot| slot.for_remotes);
                let seen = self.0.get(name).copied();
                if seen == Some(slot.map_or(0, |slot| slot.changed())) {
                    continue;
                }
                let value = slot.map_or(Value::Null, |slot| slot.value());
                let version = slot.filter(|_| !value.is_null());
                let version = version.map_or(0, |slot| slot.changed());
                if seen != Some(version) {
                    self.0.insert(name.clone(), version);
                    new.insert(name.clone(), value);
                }
            }
        });
        (!new.is_empty()).then(|| json!({ "values": new }))
    }
}
