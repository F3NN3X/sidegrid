//! The units the sensor API writes, and the base unit and factor that each one becomes.
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    /// The base unit, as `unit.schema.json` has it. None for a count.
    pub unit: Option<&'static str>,
    /// What the number is multiplied by.
    pub times: f64,
    /// 0 means "not measured", which is empty.
    pub zero_is_empty: bool,
}

const fn to(unit: &'static str, times: f64) -> Option<Scale> {
    Some(Scale {
        unit: Some(unit),
        times,
        zero_is_empty: false,
    })
}

const KIB: f64 = 1024.0;

/// What a unit becomes, or None when nobody here knows it.
pub fn scale(unit: &str) -> Option<Scale> {
    match unit {
        "%" => to("%", 1.0),
        "°C" => to("°C", 1.0),
        "W" => to("W", 1.0),
        "mW" => to("W", 1e-3),
        "V" => to("V", 1.0),
        "mV" => to("V", 1e-3),
        "A" => to("A", 1.0),
        "mA" => to("A", 1e-3),
        "dB" => to("dB", 1.0),
        "Hz" => to("Hz", 1.0),
        "kHz" => to("Hz", 1e3),
        "MHz" => to("Hz", 1e6),
        "GHz" => to("Hz", 1e9),
        "RPM" | "rpm" => to("rpm", 1.0),
        "s" => to("s", 1.0),
        "ms" => to("s", 1e-3),
        "µs" | "us" => to("s", 1e-6),
        // A count has no unit to write, and neither has the "1" that ratios come with.
        "" | "1" | "count" => Some(Scale {
            unit: None,
            times: 1.0,
            zero_is_empty: false,
        }),
        "FPS" | "fps" => Some(Scale {
            unit: Some("fps"),
            times: 1.0,
            zero_is_empty: true,
        }),
        "B" => to("B", 1.0),
        // The sensor API says KB/s and means bytes a second (widgets.md).
        "B/s" | "KB/s" => to("B/s", 1.0),
        "KB" => to("iB", KIB),
        "MB" => to("iB", KIB * KIB),
        "GB" => to("iB", KIB * KIB * KIB),
        "TB" => to("iB", KIB * KIB * KIB * KIB),
        "bit/s" | "bps" => to("bit/s", 1.0),
        "Kbps" => to("bit/s", 1e3),
        "Mbps" => to("bit/s", 1e6),
        "Gbps" => to("bit/s", 1e9),
        _ => None,
    }
}

/// The units that were met and are not known: the unit only, for us to add.
#[derive(Debug, Default)]
pub struct Unknown(BTreeSet<String>);

impl Unknown {
    pub fn add(&mut self, unit: &str) {
        self.0.insert(unit.to_string());
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn list(&self) -> Vec<&str> {
        self.0.iter().map(String::as_str).collect()
    }
}

/// Units that did not fit the value they were found with, said once each. Read through a shared reference while a list is made.
#[derive(Debug, Default)]
pub struct Said(std::cell::RefCell<BTreeSet<String>>);

impl Said {
    pub fn add(&self, unit: &str) {
        self.0.borrow_mut().insert(unit.to_string());
    }

    pub fn list(&self) -> Vec<String> {
        self.0.borrow().iter().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_become_base_units() {
        assert_eq!(
            scale("MHz").map(|s| (s.unit, s.times)),
            Some((Some("Hz"), 1e6))
        );
        assert_eq!(
            scale("KB/s").map(|s| (s.unit, s.times)),
            Some((Some("B/s"), 1.0))
        );
        assert_eq!(
            scale("GB").map(|s| (s.unit, s.times)),
            Some((Some("iB"), 1073741824.0))
        );
        assert!(scale("FPS").is_some_and(|s| s.zero_is_empty));
        assert_eq!(scale("lux"), None);
    }
}
