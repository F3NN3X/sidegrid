//! The way to a device that speaks SNMP. The script gets what plugin.json lists, and nothing it could ask with: no user, no password and no
//! number of anything else.
use super::door::No;
use super::one::lock;
use super::session::{DAY, Pause, REFUSED};
use crate::connections::device::{place, who};
use serde_json::{Map, Value, json};
use sidegrid_sources::snmp::{self, Cut, Fail, Found, Rates, Table, Who, parsed};
use sidegrid_sources::{Connection, Net};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use url::Url;

/// So many rows a table has when plugin.json says nothing.
const ROWS: usize = 256;
/// How long after a user that worked before wasn't taken. Anybody on the network can say that, in the name of the device.
const ONCE_MORE: Duration = Duration::from_secs(60);
/// How a device is called, which every one has: `sysName`.
const NAME: [u32; 9] = [1, 3, 6, 1, 2, 1, 1, 5, 0];

/// After a user or a password that weren't taken.
struct Refused {
    pause: Pause,
    /// They were taken, and not refused since.
    worked: bool,
}

impl Refused {
    fn hear<T>(&mut self, answer: &Result<T, Fail>) {
        match answer {
            Ok(_) => {
                self.pause.end();
                self.worked = true;
            }
            Err(Fail::User) if std::mem::take(&mut self.worked) => {
                self.pause.until = Some(Instant::now() + ONCE_MORE);
            }
            Err(Fail::User) => self.pause.begin(),
            Err(_) => {}
        }
    }
}

/// No `Debug`: there are keys in it.
pub struct Device {
    way: snmp::Device,
    /// Nobody tells whether the word is wrong with v2c.
    has_word: bool,
    /// The counters of each question, by its name.
    rates: Mutex<BTreeMap<String, Rates>>,
    refused: Mutex<Refused>,
}

/// What came of a question, and what there is to say of it in the log.
pub struct Got {
    pub value: Value,
    pub cut: Option<&'static str>,
}

/// `rate`: every how many seconds it is read, when how fast it grows is asked for.
fn told(rates: &mut Rates, name: String, found: &Found, rate: Option<f64>) -> Value {
    match rate {
        Some(every) => json!(rates.of(name, found, every)),
        None => found.told(),
    }
}

/// The number of a value or a column, and whether how fast it grows is asked for.
fn each<'a>(of: &'a Value, key: &str) -> Vec<(&'a String, &'a Value, bool)> {
    let all = of.as_object().into_iter().flatten();
    let one = |(name, own): (&'a String, &'a Value)| {
        (name, own.get(key).unwrap_or(own), own["as"] == "rate")
    };
    all.map(one).collect()
}

impl Device {
    pub fn new(connection: &Connection, base: &Url) -> Result<Self, String> {
        let (host, port) = place(base.as_str()).ok_or("Its address can't be used.")?;
        let who = who(connection).ok_or("Enter the user and the passwords again.")?;
        Ok(Self {
            has_word: matches!(who, Who::Community(_)),
            way: snmp::Device::new(Net::shared()?, &host, port, who),
            rates: Mutex::default(),
            refused: Mutex::new(Refused {
                pause: Pause::new(REFUSED, DAY),
                worked: false,
            }),
        })
    }

    /// Asks, unless the user and the passwords weren't taken a while ago: some devices lock out whoever tries a few times.
    async fn go<T>(&self, asks: impl Future<Output = Result<T, Fail>>) -> Result<T, No> {
        let no = |fail| No::Device(fail, self.has_word);
        if lock(&self.refused).pause.is_on() {
            return Err(no(Fail::User));
        }
        let answer = asks.await;
        lock(&self.refused).hear(&answer);
        answer.map_err(no)
    }

    /// What the device calls itself.
    pub async fn name(&self) -> Result<Option<String>, No> {
        let found = self.go(self.way.get(&[NAME.to_vec()], false)).await?;
        let name = found.first().map(Found::told);
        let name = name.as_ref().and_then(Value::as_str).map(str::trim);
        let name = name.filter(|name| !name.is_empty());
        Ok(name.map(|name| name.chars().take(60).collect()))
    }

    /// Asks what plugin.json has under this name, as it does every so many seconds.
    pub async fn ask(&self, name: &str, request: &Value, every: f64) -> Result<Got, No> {
        let wrong = || No::Path(format!("{name} has something that is no OID"));
        let read = |own: &Value| own.as_str().and_then(parsed).ok_or_else(wrong);
        let got = if request["oids"].is_object() {
            let all = each(&request["oids"], "oid");
            let names = all.iter().map(|(_, oid, _)| read(oid));
            let names = names.collect::<Result<Vec<_>, _>>()?;
            let timed = all.iter().any(|(_, _, is_rate)| *is_rate);
            let found = self.go(self.way.get(&names, timed)).await?;
            // Without an answer they stay, and the next one goes on from them.
            let mut rates = lock(&self.rates);
            let rates = rates.entry(name.to_string()).or_default();
            let all = all.into_iter().zip(&found);
            let one = |((name, _, is_rate), found): ((&String, _, bool), &Found)| {
                (
                    name.clone(),
                    told(rates, name.clone(), found, is_rate.then_some(every)),
                )
            };
            let value = Value::Object(all.map(one).collect());
            rates.turn();
            Got { value, cut: None }
        } else {
            let all = each(&request["columns"], "column");
            let columns = all.iter().map(|(_, column, _)| {
                let column = column.as_u64().and_then(|n| u32::try_from(n).ok());
                column.ok_or_else(wrong)
            });
            let columns = columns.collect::<Result<Vec<_>, _>>()?;
            let timed = all.iter().any(|(_, _, is_rate)| *is_rate);
            let most = request["most"].as_u64().map_or(ROWS, |most| most as usize);
            let entry = read(&request["table"])?;
            let table = self.go(self.way.table(&entry, &columns, most, timed));
            let table = table.await?;
            // Without an answer they stay, and the next one goes on from them.
            let mut rates = lock(&self.rates);
            let rates = rates.entry(name.to_string()).or_default();
            let rows = table.rows.iter().map(|(index, found)| {
                let index = Table::index(index);
                let mut row = Map::new();
                for ((name, _, is_rate), found) in all.iter().zip(found) {
                    let rate = is_rate.then_some(every);
                    let own = told(rates, format!("{name} {index}"), found, rate);
                    row.insert((*name).clone(), own);
                }
                row.insert("index".into(), index.into());
                Value::Object(row)
            });
            let value = rows.collect();
            rates.turn();
            Got {
                value,
                cut: table.cut.map(|cut| match cut {
                    Cut::Most => "the device has more rows than are asked for with \"most\"",
                    Cut::Circle => "the device's table goes in a circle, so it was cut off there",
                }),
            }
        };
        Ok(got)
    }
}

#[test]
fn a_user_that_worked_is_tried_once_more_soon_and_then_seldom() {
    let mut refused = Refused {
        pause: Pause::new(REFUSED, DAY),
        worked: false,
    };
    let mut left = |answer: Result<(), Fail>| {
        refused.hear(&answer);
        let left = refused.pause.until.map(|until| until - Instant::now());
        left.map_or(0, |left| left.as_secs_f64().round() as u64)
    };
    let half = REFUSED.as_secs();
    // Never taken before: at once for long, and longer each time.
    assert_eq!(left(Err(Fail::User)), half);
    assert_eq!(left(Err(Fail::User)), half * 2);
    assert_eq!(left(Ok(())), 0);
    assert_eq!(left(Err(Fail::User)), 60);
    // Without an answer nothing is known of them.
    assert_eq!(left(Err(Fail::Silent)), 60);
    assert_eq!(left(Err(Fail::User)), half);
    assert_eq!(left(Err(Fail::User)), half * 2);
}
