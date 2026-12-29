//! Which cards of a display may keep the user signed in to a site. Only the app asks, before it shows one in a window of its own
//! (desktop/src/sites): the page of the display says which card is where, and never an address. Here is decided whether it may: the user's
//! own screen, the Web page widget that comes with Sidegrid, and a site that settings.json has under safety.sites.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::{Value, json as value};
use sidegrid_sources::Host;
use std::sync::Arc;

/// What a site can be told that it is on, besides this PC.
const DEVICES: [&str; 5] = ["iphone", "android", "ipad", "android-tablet", "tv"];
const WIDGET: &str = "sidegrid/web-page";
/// Where the user's own screens are. One of a package can't be believed with this.
const OWN: &str = "mine/";

pub async fn of_display(State(shared): State<Arc<Shared>>, Path(id): Path<String>) -> Answer {
    let told = shared.logic.told(&id).ok_or_else(Wrong::missing)?;
    let pages = shared.frames();
    let allowed = shared.values.setting("safety.sites").unwrap_or_default();
    let is_allowed = |address: &str| {
        let origin = shared.outside(address);
        origin.is_some_and(|origin| {
            let is_open = origin.starts_with("https://") || pages.contains(&origin);
            let mut all = allowed.as_array().into_iter().flatten();
            is_open && all.any(|one| one.as_str().is_some_and(|one| is_same(one, &origin)))
        })
    };
    let own = told
        .screen
        .as_ref()
        .filter(|screen| screen.name.starts_with(OWN));
    let all: Vec<_> = {
        let all = allowed.as_array().into_iter().flatten();
        let all = all.filter_map(Value::as_str);
        all.filter(|one| is_allowed(one)).collect()
    };
    let shown = told.screen.as_ref().map(|screen| &screen.name);
    let mut sites = own.map_or_else(Vec::new, |screen| kept(&screen.shown.screen));
    sites.retain(|site| site["address"].as_str().is_some_and(is_allowed));
    Ok(json(
        StatusCode::OK,
        &value!({ "screen": shown, "sites": sites, "pages": pages, "allowed": all }),
    ))
}

/// However somebody wrote it, such as with a capital letter.
fn is_same(written: &str, origin: &str) -> bool {
    url::Url::parse(written).is_ok_and(|url| url.origin().ascii_serialization() == origin)
}

/// One line of letters that can go into a request.
fn is_agent(text: &str) -> bool {
    (1..=300).contains(&text.len()) && text.bytes().all(|one| (b' '..=b'~').contains(&one))
}

/// The cards that ask for it, with the address that is written on them.
fn kept(screen: &Value) -> Vec<Value> {
    let list = |of: &Value, key: &str| of[key].as_array().cloned().unwrap_or_default();
    let one = |card: &Value, page: Option<&Value>| {
        let settings = &card["settings"];
        let asks = card["widget"] == WIDGET && settings["keep"] == true;
        let (id, address) = (card["id"].as_str()?, settings["url"].as_str()?.trim());
        let mut site = value!({ "card": id, "address": address });
        // What nobody could have chosen is as if nothing was.
        let zoom = settings["zoom"].as_f64();
        zoom.filter(|zoom| (50.0..=150.0).contains(zoom))
            .inspect(|zoom| site["zoom"] = (*zoom).into());
        if settings["runs"] == true {
            site["runs"] = true.into();
        }
        match settings["sees"].as_str() {
            Some("own") => {
                let agent = settings["agent"].as_str().map(str::trim);
                agent
                    .filter(|agent| is_agent(agent))
                    .inspect(|agent| site["agent"] = (*agent).into());
            }
            Some(sees) if DEVICES.contains(&sees) => site["sees"] = sees.into(),
            _ => {}
        }
        page.inspect(|page| site["page"] = (*page).clone());
        asks.then_some(site)
    };
    let mut found = Vec::new();
    for page in list(screen, "pages") {
        let cards = list(&page, "cards");
        found.extend(cards.iter().filter_map(|card| one(card, Some(&page["id"]))));
    }
    let pinned = list(screen, "pinned");
    found.extend(pinned.iter().filter_map(|card| one(card, None)));
    found
}
