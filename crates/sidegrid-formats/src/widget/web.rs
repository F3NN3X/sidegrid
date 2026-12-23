//! The web element: which pages it can show, as far as its file says.
use super::Check;
use crate::finding::Rule;
use crate::names::{Slot, slots};
use crate::plugin::public_problem;
use crate::used::{PAGES, Typed};
use serde_json::Value;
use std::collections::BTreeSet;
use url::Url;

impl Check<'_> {
    /// A page written out names its host. A page the user types is theirs. Anything else, such as a host filled in from a
    /// setting, could be any page.
    pub(super) fn web(&mut self, text: &str, at: &str) {
        let Some(open) = text.find('{') else {
            if let Some(host) = self.written_host(text, at) {
                self.reach_host(&host);
            }
            return;
        };
        let host = text[..open].strip_prefix("https://");
        let has_host = host.is_some_and(|host| host.contains(['/', '?', '#']));
        self.typed_in(
            text,
            if has_host {
                Typed::Address
            } else {
                Typed::Page
            },
        );
        self.sends_values(text, host.filter(|_| has_host));
        let whole_setting = slots(text).ok().is_some_and(|found| {
            matches!(found.as_slice(), [Slot::Value { name, format: None }]
                if text == format!("{{{name}}}")
                    && name.strip_prefix("set.").is_some_and(|id| self.empty_text.contains(id)))
        });
        if whole_setting {
            self.reach.web(
                "web:yours".into(),
                "Web pages you choose".into(),
                PAGES.into(),
            );
            self.web_set(text, at);
            return;
        }
        // A setting that has a page by default or by a preset shows that page, or one that can't be told.
        if slots(text).ok().is_some_and(|found| {
            matches!(found.as_slice(), [Slot::Value { name, format: None }]
                if text == format!("{{{name}}}") && name.starts_with("set."))
        }) {
            self.web_set(text, at);
            if !self
                .set_values
                .contains_key(text.trim_matches(['{', '}']).trim_start_matches("set."))
            {
                self.reach_any();
            }
            return;
        }
        let before = &text[..open];
        if before.contains("://") && !before.starts_with("https://") {
            self.not_https(at);
            return;
        }
        // The host is written out when something ends it before the first brace.
        let rest = before.strip_prefix("https://");
        if let Some(rest) = rest.filter(|r| r.contains(['/', '?', '#']))
            && let Some(host) = self.written_host(
                &format!(
                    "https://{}",
                    rest.split(['/', '?', '#']).next().unwrap_or_default()
                ),
                at,
            )
        {
            self.reach_host(&host);
            return;
        }
        if let Some(rest) = rest
            && rest.contains('@')
        {
            self.name_before_at(at);
            return;
        }
        self.reach_any();
    }

    /// Values in the address of a page: whoever has that page gets them, which showing them doesn't say. What the user typed in a setting is
    /// theirs to give.
    fn sends_values(&mut self, text: &str, host: Option<&str>) {
        let names = slots(text)
            .into_iter()
            .flatten()
            .flat_map(|slot| match slot {
                Slot::Value { name, .. } => vec![name],
                Slot::Of(a, b) => vec![a, b],
            });
        let names: BTreeSet<String> = names.filter(|name| !name.starts_with("set.")).collect();
        if names.is_empty() {
            return;
        }
        let host = host.and_then(|host| host.split(['/', '?', '#']).next());
        let to = host.unwrap_or("any web page");
        for name in names {
            let what = match name.split_once('.') {
                Some(("item", field)) => format!("{field} of each row"),
                _ => name.clone(),
            };
            self.reach.web(
                format!("web-sends:{name}@{}", host.unwrap_or("any")),
                "Sends a value to a web page".into(),
                format!("Sends this to {to}, in the address of the page it shows: {what}."),
            );
        }
    }

    /// The pages a card of a package's screen makes a widget show, by the settings it gives it.
    pub(super) fn web_by_card(&mut self, widget: &Value, card: &Value, at: &str) {
        let mut pages: Vec<String> = Vec::new();
        super::card::objects(widget, &mut |o| {
            pages.extend(o.get("web").and_then(Value::as_str).map(str::to_string));
        });
        for page in pages {
            for (id, value) in card
                .get("settings")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
            {
                let slot = format!("{{set.{id}}}");
                let text = super::plain(value);
                if !page.contains(&slot) || text.is_empty() {
                    continue;
                }
                let filled = page.replace(&slot, &text);
                if text.contains('{') || !filled.contains("://") {
                    self.reach_any();
                } else {
                    self.web(&filled, &format!("{at}.settings.{id}"));
                }
            }
        }
    }

    /// The pages a setting is set to by its default and by presets.
    fn web_set(&mut self, text: &str, at: &str) {
        let id = text.trim_matches(['{', '}']).trim_start_matches("set.");
        for value in self.set_values.get(id).cloned().unwrap_or_default() {
            if value.starts_with("https://") {
                if let Some(host) = self.written_host(&value, at) {
                    self.reach_host(&host);
                }
            } else if value.contains("://") {
                self.not_https(at);
            } else {
                self.reach_any();
            }
        }
    }

    fn written_host(&mut self, text: &str, at: &str) -> Option<String> {
        let Ok(url) = Url::parse(text) else {
            self.sink.error(
                Rule::Meaning,
                at,
                format!("\"{text}\" is not an address"),
                "write it as https://example.com/page",
            );
            return None;
        };
        if url.scheme() != "https" {
            self.not_https(at);
            return None;
        }
        if !url.username().is_empty() || url.password().is_some() || text.contains('@') {
            self.name_before_at(at);
            return None;
        }
        // At any port, but only what is reachable from everywhere: one of the user's own is typed by the user.
        let mut plain = url.clone();
        let _ = plain.set_port(None);
        if let Some(why) = public_problem(plain.as_str()) {
            self.sink.error(
                Rule::Meaning,
                at,
                why,
                "name a page on the internet, or let the user type the address in a setting",
            );
            return None;
        }
        url.host_str().map(str::to_string)
    }

    fn not_https(&mut self, at: &str) {
        self.sink.error(
            Rule::Meaning,
            at,
            "a web page is shown only over https",
            "start the address with https://",
        );
    }

    fn name_before_at(&mut self, at: &str) {
        self.sink.error(
            Rule::Meaning,
            at,
            "the address has a name in front of an @, which hides which page it really is",
            "write the address without a name and an @",
        );
    }

    fn reach_host(&mut self, host: &str) {
        self.reach.web(
            format!("web:{host}"),
            host.to_string(),
            format!("Shows web pages from {host}."),
        );
    }

    fn reach_any(&mut self) {
        self.reach.web(
            "web:any".into(),
            "Any web page".into(),
            "Can show any web page.".into(),
        );
    }
}
