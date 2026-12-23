//! What Themely shows of its packages: texts, pictures, prices and stars. Nobody signed any of it, and it decides nothing.
use super::ask::{is_page, is_picture};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MOST_PICTURES: usize = 12;
const MOST_TAGS: usize = 20;
const MOST_CHANGES: usize = 20;
const LONGEST_LINE: usize = 300;
const LONGEST_TEXT: usize = 20_000;

/// By the id of the package.
pub type Shelf = BTreeMap<String, Shown>;

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Shown {
    about: String,
    description: String,
    tags: Vec<String>,
    url: String,
    icon: String,
    pictures: Vec<String>,
    author: Author,
    price: Option<Price>,
    rating: Option<Rating>,
    downloads: Option<u64>,
    released: String,
    changes: Vec<Changed>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Author {
    name: String,
    url: String,
}

#[derive(Deserialize)]
struct Price {
    amount: f64,
    currency: String,
}

#[derive(Deserialize)]
struct Rating {
    average: f64,
    count: u64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Changed {
    version: String,
    text: String,
    at: String,
}

fn short(text: &str, most: usize) -> String {
    text.chars().take(most).collect()
}

/// Those that can be read. One that can't takes nobody the others.
pub fn read(bytes: &[u8]) -> Option<Shelf> {
    let doc: Value = serde_json::from_slice(bytes).ok()?;
    let one = |own: &Value| {
        let id = own["id"].as_str()?.to_string();
        Some((id, Shown::deserialize(own).ok()?))
    };
    Some(doc["packages"].as_array()?.iter().filter_map(one).collect())
}

impl Shown {
    /// Its pictures that lie on Themely, the icon first when there is one.
    pub fn pictures(&self) -> impl Iterator<Item = &str> {
        let pictures = self.pictures.iter().take(MOST_PICTURES);
        let all = [&self.icon].into_iter().chain(pictures);
        all.map(String::as_str)
            .filter(|address| is_picture(address))
    }

    /// Whether it says that it costs nothing.
    pub fn is_free(&self) -> bool {
        self.price.as_ref().is_some_and(|own| own.amount == 0.0)
    }

    /// As `WireMarketShown`.
    pub fn told(&self) -> Value {
        let line = |text: &str| short(text, LONGEST_LINE);
        let pictures = self.pictures.iter().take(MOST_PICTURES);
        let pictures: Vec<_> = pictures.filter(|address| is_picture(address)).collect();
        let tags = self.tags.iter().take(MOST_TAGS).map(|tag| line(tag));
        let changes = self.changes.iter().take(MOST_CHANGES).map(|own| {
            json!({ "version": line(&own.version), "text": short(&own.text, LONGEST_TEXT), "at": line(&own.at) })
        });
        let mut told = json!({
            "about": line(&self.about), "description": short(&self.description, LONGEST_TEXT),
            "tags": tags.collect::<Vec<_>>(), "pictures": pictures, "author": line(&self.author.name),
            "changes": changes.collect::<Vec<_>>(),
        });
        let mut add = |name: &str, what: Value| told[name] = what;
        if is_page(&self.url) {
            add("url", self.url.as_str().into());
        }
        if is_picture(&self.icon) {
            add("icon", self.icon.as_str().into());
        }
        if is_page(&self.author.url) {
            add("authorUrl", self.author.url.as_str().into());
        }
        if let Some(own) = self.price.as_ref().filter(|own| own.amount >= 0.0) {
            add(
                "price",
                json!({ "amount": own.amount, "currency": line(&own.currency) }),
            );
        }
        if let Some(own) = self.rating.as_ref().filter(|own| own.count > 0) {
            add(
                "rating",
                json!({ "average": own.average, "count": own.count }),
            );
        }
        if let Some(downloads) = self.downloads {
            add("downloads", downloads.into());
        }
        if !self.released.is_empty() {
            add("released", line(&self.released).into());
        }
        told
    }
}
