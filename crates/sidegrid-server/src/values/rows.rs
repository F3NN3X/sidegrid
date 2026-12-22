//! A list as it is held: each row with when it changed, so whoever has an older one gets only what is new since then.
use serde_json::Value;

/// So many rows that went are remembered. Whoever has an older list than that gets it whole.
const GONE: usize = 64;

struct Row {
    /// The value of its key, as text.
    key: String,
    value: Value,
    changed: u64,
}

pub struct Rows {
    /// The field that names a row.
    field: String,
    rows: Vec<Row>,
    /// Since when it has been this list, and not empty or another: from before that, it has to come whole.
    whole: u64,
    /// When its order was last another one, or a row came.
    ordered: u64,
    gone: Vec<(String, u64)>,
}

fn key_of(row: &Value, field: &str) -> String {
    match row.get(field) {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

impl Rows {
    pub fn new(field: &str, rows: Vec<Value>, version: u64) -> Self {
        let row = |value: Value| Row {
            key: key_of(&value, field),
            value,
            changed: version,
        };
        Self {
            field: field.to_string(),
            rows: rows.into_iter().map(row).collect(),
            whole: version,
            ordered: version,
            gone: Vec::new(),
        }
    }

    pub fn is(&self, rows: &[Value]) -> bool {
        self.rows.len() == rows.len() && self.rows.iter().zip(rows).all(|(a, b)| a.value == *b)
    }

    /// Takes the place of what was there. Rows are told apart by their key.
    pub fn replace(&mut self, rows: Vec<Value>, version: u64) {
        let mut old = std::mem::take(&mut self.rows);
        let mut order = old.iter().map(|r| r.key.clone()).collect::<Vec<_>>();
        for value in rows {
            let key = key_of(&value, &self.field);
            // Most lists keep their order, so the row is nearly always the first that is left.
            let row = match old.iter().position(|r| r.key == key) {
                Some(at) => {
                    let row = old.remove(at);
                    let changed = if row.value == value {
                        row.changed
                    } else {
                        version
                    };
                    Row {
                        key,
                        value,
                        changed,
                    }
                }
                None => Row {
                    key,
                    value,
                    changed: version,
                },
            };
            self.rows.push(row);
        }
        order.retain(|key| !old.iter().any(|r| r.key == *key));
        if !order.iter().eq(self.rows.iter().map(|r| &r.key)) {
            self.ordered = version;
        }
        self.gone
            .retain(|(key, _)| !self.rows.iter().any(|r| r.key == *key));
        self.gone.extend(old.into_iter().map(|r| (r.key, version)));
        if self.gone.len() > GONE {
            self.gone.clear();
            self.whole = version;
        }
    }

    /// From here on everybody gets it whole again.
    pub fn again(&mut self, version: u64) {
        self.whole = version;
    }

    /// Whether a list of this version can be made into this one by rows alone.
    pub fn goes_on_from(&self, seen: u64) -> bool {
        seen >= self.whole
    }

    /// Each row that has a key, with it.
    pub fn each(&self) -> impl Iterator<Item = (&str, &Value)> {
        let has_key = |r: &&Row| !r.value[&self.field].is_null();
        let rows = self.rows.iter().filter(has_key);
        rows.map(|r| (r.key.as_str(), &r.value))
    }

    pub fn all(&self) -> Value {
        self.rows.iter().map(|r| r.value.clone()).collect()
    }

    /// What changed since a version, as `WireRows`.
    pub fn since(&self, seen: u64) -> Value {
        let mut told = serde_json::Map::new();
        told.insert("key".into(), self.field.as_str().into());
        let new = self.rows.iter().filter(|r| r.changed > seen);
        let set: serde_json::Map<_, _> = new.map(|r| (r.key.clone(), r.value.clone())).collect();
        if !set.is_empty() {
            told.insert("set".into(), set.into());
        }
        let gone = self.gone.iter().filter(|(_, when)| *when > seen);
        let gone: Vec<&str> = gone.map(|(key, _)| key.as_str()).collect();
        if !gone.is_empty() {
            told.insert("gone".into(), gone.into());
        }
        if self.ordered > seen {
            let order: Vec<&str> = self.rows.iter().map(|r| r.key.as_str()).collect();
            told.insert("order".into(), order.into());
        }
        told.into()
    }
}
