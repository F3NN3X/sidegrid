//! Which device a site is told that it is on. Some have a page of their own for a phone, which suits a narrow card. All that a site is told
//! of it says the same: the name of the browser, what goes with each request, whether it is a phone, and whether it is touched. Nothing else
//! is made up, and what a site refuses it goes on refusing.
use serde::Deserialize;
use serde_json::{Value, json};

/// As in the settings of the Web page widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Device {
    Iphone,
    Android,
    Ipad,
    AndroidTablet,
    Tv,
}

/// Without anything: this PC, as the engine says it by itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Client {
    #[serde(default)]
    sees: Option<Device>,
    /// The user's own name of a browser, instead of a device.
    #[serde(default)]
    agent: Option<String>,
}

/// The most letters of one's own.
const LONGEST: usize = 300;

impl Client {
    /// What the browser is called. None: as the engine says. `version`: that of the engine, such as 143.0.3650.96.
    pub fn agent(&self, version: &str) -> Option<String> {
        const APPLE: &str =
            "AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1";
        let chrome = format!(
            "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{}.0.0.0",
            major(version)
        );
        let Some(device) = self.sees else {
            // One line of letters that go into a request, and the rest is as if nothing was written.
            let is_plain = |text: &&String| {
                text.len() <= LONGEST && text.bytes().all(|one| (b' '..=b'~').contains(&one))
            };
            let own = self.agent.as_ref().filter(is_plain);
            return own
                .map(|text| text.trim().to_owned())
                .filter(|text| !text.is_empty());
        };
        // As each of these writes it, which is the same for all of its kind.
        Some(match device {
            Device::Iphone => {
                format!("Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) {APPLE}")
            }
            Device::Ipad => format!("Mozilla/5.0 (iPad; CPU OS 18_7 like Mac OS X) {APPLE}"),
            Device::Android => {
                format!("Mozilla/5.0 (Linux; Android 10; K) {chrome} Mobile Safari/537.36")
            }
            Device::AndroidTablet => {
                format!("Mozilla/5.0 (Linux; Android 10; K) {chrome} Safari/537.36")
            }
            Device::Tv => {
                format!("Mozilla/5.0 (SMART-TV; Linux; Tizen 8.0) {chrome} TV Safari/537.36")
            }
        })
    }

    /// The same for the engine: what else goes with that name. Each is a method of its debugging protocol, and what it is told. It isn't told
    /// to lay a page out as on a phone: a card is as narrow as it is, and the engine has no zoom then.
    pub fn calls(&self, version: &str) -> Vec<(&'static str, Value)> {
        const NAMED: &str = "Emulation.setUserAgentOverride";
        let Some(agent) = self.agent(version) else {
            return Vec::new();
        };
        // With no more than this the engine says nothing of Windows besides.
        let mut named = json!({ "userAgent": agent });
        let Some(device) = self.sees else {
            return vec![(NAMED, named)];
        };
        let platform = match device {
            Device::Iphone => "iPhone",
            Device::Ipad => "iPad",
            Device::Android | Device::AndroidTablet => "Linux armv81",
            Device::Tv => "Linux armv7l",
        };
        named["platform"] = platform.into();
        // Only a browser made of Chromium says more than its name.
        let more = match device {
            Device::Android => Some(("Pixel 9", "Mobile")),
            Device::AndroidTablet => Some(("Pixel Tablet", "Tablet")),
            _ => None,
        };
        if let Some((model, form)) = more {
            let brands = |version: &str| {
                json!([
                    { "brand": "Chromium", "version": version },
                    { "brand": "Google Chrome", "version": version },
                    { "brand": "Not_A Brand", "version": "99" },
                ])
            };
            named["userAgentMetadata"] = json!({
                "brands": brands(major(version)),
                "fullVersionList": brands(version),
                "platform": "Android",
                "platformVersion": "16.0.0",
                "architecture": "",
                "bitness": "",
                "wow64": false,
                "model": model,
                "mobile": form == "Mobile",
                "formFactors": [form],
            });
        }
        let mut all = vec![(NAMED, named)];
        if device != Device::Tv {
            let touched = json!({ "enabled": true, "maxTouchPoints": 5 });
            all.push(("Emulation.setTouchEmulationEnabled", touched));
        }
        all
    }
}

fn major(version: &str) -> &str {
    version.split('.').next().unwrap_or_default()
}

#[test]
fn a_site_is_told_of_one_device_only() {
    let of = |client: Value| serde_json::from_value::<Client>(client).expect("one");
    let version = "143.0.3650.96";
    let all = |client: Value| {
        let client = of(client);
        (client.agent(version), client.calls(version))
    };
    assert_eq!(all(json!({})), (None, Vec::new()));

    let (agent, calls) = all(json!({ "sees": "android" }));
    let agent = agent.expect("a name");
    assert!(agent.contains("Chrome/143.0.0.0 Mobile "), "{agent}");
    assert_eq!(calls[0].1["userAgent"], agent.as_str());
    let more = &calls[0].1["userAgentMetadata"];
    assert_eq!(
        (&more["mobile"], &more["platform"]),
        (&json!(true), &json!("Android"))
    );
    assert_eq!(more["brands"][0]["version"], "143");
    let (agent, calls) = all(json!({ "sees": "android-tablet" }));
    assert!(!agent.expect("a name").contains("Mobile"));
    assert_eq!(calls[0].1["userAgentMetadata"]["mobile"], false);
    // Safari has none of that.
    let (_, calls) = all(json!({ "sees": "iphone" }));
    assert_eq!(calls[0].1.get("userAgentMetadata"), None);

    let own = |text: &str| all(json!({ "agent": text }));
    let (agent, calls) = own(" My browser/1 ");
    assert_eq!(agent.as_deref(), Some("My browser/1"));
    assert_eq!(calls[0].1, json!({ "userAgent": "My browser/1" }));
    for wrong in [
        "",
        "  ",
        "a\r\nCookie: b",
        "a\tb",
        "ünique",
        &"a".repeat(301),
    ] {
        assert_eq!(own(wrong), (None, Vec::new()), "{wrong:?}");
    }
}
