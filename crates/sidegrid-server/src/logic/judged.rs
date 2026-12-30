//! Rules and alerts as their file has them: whether each is true now. Also those of a screen that no display shows, and those that are
//! off.
use super::files::{counts_down, is_undecided};
use super::look::View;
use crate::values::Values;
use crate::values::known::Known;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use sidegrid_formats::types::{Alert, Condition, IslandRule, Rule};
use sidegrid_logic::{holds, names_in, reads_changes};
use std::collections::{BTreeMap, BTreeSet};

/// What has something to wait for.
pub trait Waits: DeserializeOwned {
    /// All it asks for, and first when it begins. Nothing for an alert that waits for a notification.
    fn asks(self) -> Vec<Condition>;
}

impl Waits for Rule {
    fn asks(self) -> Vec<Condition> {
        vec![self.when]
    }
}

impl Waits for IslandRule {
    fn asks(self) -> Vec<Condition> {
        vec![self.when]
    }
}

impl Waits for Alert {
    fn asks(self) -> Vec<Condition> {
        let until = self.until.filter(|_| self.when.is_some());
        self.when.into_iter().chain(until).collect()
    }
}

/// Whether the server can say of this at any time whether it holds, without a page, a display or what was before.
pub fn can_decide(condition: &Condition) -> bool {
    !is_undecided(condition) && !counts_down(condition) && !reads_changes(condition)
}

/// What this rule or alert asks for. None when it can't be read.
pub fn when_of<T: Waits>(one: &Value) -> Option<Vec<Condition>> {
    serde_json::from_value::<T>(one.clone()).ok().map(T::asks)
}

/// `never`: `page`, it asks for what only a page knows, or `unread`, it is of another version. `lacks`: the values that nobody knows
/// now. `own`: what only this screen has.
pub fn judged(
    all: &[Value],
    values: &Values,
    own: BTreeMap<&'static str, Value>,
    when_of: impl Fn(&Value) -> Option<Vec<Condition>>,
) -> Vec<Value> {
    let read: Vec<_> = all.iter().map(when_of).collect();
    let names = read.iter().flatten().filter_map(|asks| asks.first());
    let names: BTreeSet<String> = names.flat_map(names_in).collect();
    let known = Known::once(names.into_iter().collect(), values);
    let view = View { known: &known, own };
    let one = |asks: &Option<Vec<Condition>>| {
        let Some(asks) = asks else {
            return json!({ "holds": false, "never": "unread" });
        };
        if asks.iter().any(is_undecided) {
            return json!({ "holds": false, "never": "page" });
        }
        let Some(when) = asks.first() else {
            return json!({ "holds": false });
        };
        // A countdown that isn't there is no reading that is missing: nothing counts down.
        let isnt = |name: &String| {
            !view.own.contains_key(name.as_str()) && known.get(name).is_none_or(Value::is_null)
        };
        let lacks: Vec<String> = names_in(when).into_iter().filter(isnt).collect();
        json!({ "holds": holds(when, &view, None), "lacks": lacks })
    };
    read.iter().map(one).collect()
}

/// The same of alerts, which also never hold when they ask for a countdown: `never` is `countdown` then.
pub fn judged_alerts(
    all: &[Value],
    values: &Values,
    when_of: impl Fn(&Value) -> Option<Vec<Condition>>,
) -> Vec<Value> {
    let mut told = judged(all, values, BTreeMap::new(), &when_of);
    for (one, told) in all.iter().zip(&mut told) {
        let counts = when_of(one).is_some_and(|asks| asks.iter().any(counts_down));
        if counts && told["never"].is_null() {
            *told = json!({ "holds": false, "never": "countdown" });
        }
    }
    told
}
