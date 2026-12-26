//! What stays while the pages change: how each is put, the rail, and how much room they take together.
use super::grid::{Place, crossing, inside, overlap, place};
use super::{Run, items, text};
use crate::explain::join;
use crate::finding::Rule;
use crate::widget;
use serde_json::Value;

/// One pinned item that has a place on the grid, with the pages it is on (none: all).
struct Placed {
    name: String,
    index: usize,
    place: Place,
    pages: Option<Vec<String>>,
    /// Lies over the page, instead of keeping its cells.
    float: bool,
}

impl Run<'_> {
    pub(super) fn pinned(&mut self) {
        let (mut rail_ids, mut placed) = (Vec::new(), Vec::new());
        for (k, item) in items(self.doc.get("pinned")).iter().enumerate() {
            let at = format!("pinned[{k}]");
            self.ids
                .push((join(&at, "id"), text(item, "id").to_string()));
            self.shape(item, &at);
            if item.get("widget").is_some() {
                self.card(item, &at);
                self.colors(item, self.doc.get("theme"), &at);
            }
            if let Some(rail) = item.get("rail").and_then(Value::as_array) {
                self.rail(rail, &at, &mut rail_ids);
            }
            let pages = item.get("pages").and_then(Value::as_array).map(|all| {
                all.iter()
                    .filter_map(|p| p.as_str().map(str::to_string))
                    .collect::<Vec<_>>()
            });
            for (i, id) in pages.iter().flatten().enumerate() {
                self.page(id, &format!("{}[{i}]", join(&at, "pages")));
            }
            if let Some(at_grid) = place(item.get("at")) {
                inside(at_grid, self.grid, &join(&at, "at"), self.sink);
                if item.get("off") != Some(&Value::Bool(true)) {
                    placed.push(Placed {
                        name: text(item, "id").to_string(),
                        index: k,
                        place: at_grid,
                        pages,
                        float: text(item, "mode") == "float",
                    });
                }
            }
        }
        self.unique("rail item", &rail_ids);
        self.crossing(&placed);
        self.under(&placed);
        self.room();
    }

    /// Which of the fields go together.
    fn shape(&mut self, item: &Value, at: &str) {
        let has = |key: &str| item.get(key).is_some();
        let one_of = |sink: &mut crate::finding::Sink, a: &str, b: &str| match (has(a), has(b)) {
            (true, true) => sink.error(
                Rule::Meaning,
                at,
                format!("it has both \"{a}\" and \"{b}\""),
                "keep only one of them",
            ),
            (false, false) => sink.error(
                Rule::Complete,
                at,
                format!("it needs \"{a}\" or \"{b}\""),
                "add one of them",
            ),
            _ => {}
        };
        one_of(self.sink, "widget", "rail");
        one_of(self.sink, "edge", "at");
        if has("rail") && has("look") {
            self.sink.error(
                Rule::Meaning,
                &join(at, "look"),
                "a rail has no \"look\": that is for widgets",
                "remove \"look\"",
            );
        }
        if has("widget") && has("style") {
            self.sink.error(
                Rule::Meaning,
                &join(at, "style"),
                "only a rail has a \"style\": a widget has \"look\"",
                "remove \"style\"",
            );
        }
        if has("at") && !has("edge") {
            for key in ["size", "inset", "drawer"] {
                if has(key) {
                    self.sink.error(
                        Rule::Meaning,
                        &join(at, key),
                        format!("\"{key}\" is only for an item on an edge"),
                        format!("remove \"{key}\", or use \"edge\" instead of \"at\""),
                    );
                }
            }
        }
        if has("edge") && !has("size") {
            self.sink.error(
                Rule::Complete,
                at,
                "an item on an edge needs \"size\"",
                "add \"size\": its width or height in px",
            );
        }
        if has("drawer") && text(item, "mode") != "float" {
            self.sink.error(
                Rule::Meaning,
                &join(at, "drawer"),
                "\"drawer\" is only for \"mode\": \"float\"",
                "add \"mode\": \"float\", or remove \"drawer\"",
            );
        }
    }

    fn rail(&mut self, rail: &[Value], at: &str, ids: &mut Vec<(String, String)>) {
        let at = join(at, "rail");
        let mut pages = 0;
        for (i, item) in rail.iter().enumerate() {
            let here = format!("{at}[{i}]");
            pages += usize::from(item.get("pages").is_some());
            if item.get("id").is_some() {
                ids.push((join(&here, "id"), text(item, "id").to_string()));
            }
            if item.get("widget").is_some() {
                self.card(item, &here);
                self.colors(item, self.doc.get("theme"), &here);
            } else if item.get("tap").is_some() {
                if let Some(badge) = item.get("badge") {
                    widget::condition(
                        badge,
                        self.scope,
                        self.scene,
                        &join(&here, "badge"),
                        self.used,
                        self.sink,
                    );
                }
                for key in ["tap", "hold"] {
                    if let Some(action) = item.get(key) {
                        widget::action(
                            action,
                            self.scope,
                            self.scene,
                            &join(&here, key),
                            self.used,
                            self.sink,
                        );
                    }
                }
            }
        }
        if pages > 1 {
            self.sink.error(
                Rule::Meaning,
                &at,
                format!("the rail has {pages} items for the pages, and one is all it takes"),
                "keep one {\"pages\": true}",
            );
        }
    }

    /// Items on the grid that lie on each other, on a page that both are on.
    fn crossing(&mut self, placed: &[Placed]) {
        for (i, a) in placed.iter().enumerate() {
            for b in &placed[i + 1..] {
                let together = match (&a.pages, &b.pages) {
                    (Some(x), Some(y)) => x.iter().any(|p| y.contains(p)),
                    _ => true,
                };
                let pair = [(a.name.clone(), a.place), (b.name.clone(), b.place)];
                if together && !crossing(&pair).is_empty() {
                    self.sink.error(
                        Rule::Meaning,
                        &format!("pinned[{}]", b.index),
                        format!("\"{}\" and \"{}\" lie on each other", a.name, b.name),
                        "move one, or give them different pages",
                    );
                }
            }
        }
    }

    /// A pinned item in place keeps its cells on its pages: a card under it is hidden, unless the item floats.
    fn under(&mut self, placed: &[Placed]) {
        for pin in placed.iter().filter(|p| !p.float) {
            for page in items(self.doc.get("pages")) {
                let id = text(page, "id");
                let here = pin
                    .pages
                    .as_ref()
                    .is_none_or(|all| all.iter().any(|p| p == id));
                if !here || page.get("pinned") == Some(&Value::Bool(false)) {
                    continue;
                }
                let covered: Vec<(String, Place)> = items(page.get("cards"))
                    .iter()
                    .filter(|c| c.get("off") != Some(&Value::Bool(true)))
                    .filter_map(|c| Some((text(c, "id").to_string(), place(c.get("at"))?)))
                    .filter(|(_, at)| overlap(*at, pin.place))
                    .collect();
                for (card, _) in covered {
                    self.sink.warning(
                        Rule::Meaning,
                        &format!("pinned[{}]", pin.index),
                        format!(
                            "the card \"{card}\" on page \"{id}\" is under the pinned \"{}\"",
                            pin.name
                        ),
                        "move it, or give the pinned item \"mode\": \"float\" to lay it over the page",
                    );
                }
            }
        }
    }

    /// What the items on the edges take off a page has to leave at least half of the display each way.
    fn room(&mut self) {
        let size = |key: &str| {
            self.doc
                .pointer(&format!("/size/{key}"))
                .and_then(Value::as_f64)
                .unwrap_or_default()
        };
        let (width, height) = (size("width"), size("height"));
        for page in items(self.doc.get("pages")) {
            if page.get("pinned") == Some(&Value::Bool(false)) {
                continue;
            }
            let id = text(page, "id");
            let (mut across, mut down) = (0.0, 0.0);
            for item in items(self.doc.get("pinned")) {
                let here = item
                    .get("pages")
                    .and_then(Value::as_array)
                    .is_none_or(|all| all.iter().any(|p| p.as_str() == Some(id)));
                let takes =
                    text(item, "mode") != "float" && item.get("off") != Some(&Value::Bool(true));
                let number = |key: &str| item.get(key).and_then(Value::as_f64).unwrap_or_default();
                let px = number("size") + number("inset");
                if here && takes {
                    match text(item, "edge") {
                        "left" | "right" => across += px,
                        "top" | "bottom" => down += px,
                        _ => {}
                    }
                }
            }
            for (taken, whole, way) in [(across, width, "across"), (down, height, "down")] {
                if taken > whole / 2.0 {
                    self.sink.warning(
                        Rule::Meaning,
                        "pinned",
                        format!(
                            "on page \"{id}\" the pinned items take {taken} px {way}, and that is more than half of {whole} px"
                        ),
                        "make them smaller, or let them float",
                    );
                }
            }
        }
    }
}
