//! Steam: the user's own key, and who they are. That is their profile's address, or what Steam says when they sign in on its page
//! (OpenID). It tells who they are and nothing more: there is no token.
use super::{Ticket, send};
use crate::net::Pace;
use serde_json::Value;
use url::Url;
use url::form_urlencoded::byte_serialize;

pub const API: &str = "https://api.steampowered.com";
pub const KEY: &str = "key";
/// The field with who the user is.
pub const ACCOUNT: &str = "account";

const PAGE: &str = "https://steamcommunity.com/openid/login";
const NS: &str = "http://specs.openid.net/auth/2.0";
const ANYONE: &str = "http://specs.openid.net/auth/2.0/identifier_select";
const CLAIMED: &str = "https://steamcommunity.com/openid/id/";
/// What Steam has to have signed: anything else could be put in later.
const SIGNED: [&str; 6] = [
    "op_endpoint",
    "claimed_id",
    "identity",
    "return_to",
    "response_nonce",
    "assoc_handle",
];
/// All that such an answer can have in it. Nothing else goes on to Steam.
const NAMES: [&str; 11] = [
    "openid.ns",
    "openid.mode",
    "openid.op_endpoint",
    "openid.claimed_id",
    "openid.identity",
    "openid.return_to",
    "openid.response_nonce",
    "openid.invalidate_handle",
    "openid.assoc_handle",
    "openid.signed",
    "openid.sig",
];
/// The number of the first account. An account's own number is added to it.
const FIRST: u64 = 76_561_197_960_265_728;

/// Whether this is the number of one person's account.
pub(crate) fn is_id(id: &str) -> bool {
    let number = id.parse::<u64>().ok().and_then(|n| n.checked_sub(FIRST));
    id.len() == 17
        && id.bytes().all(|b| b.is_ascii_digit())
        && number.is_some_and(|n| n > 0 && n <= u64::from(u32::MAX))
}

/// What the user gave as their account.
#[derive(Debug, PartialEq)]
pub(crate) enum Account {
    Id(String),
    /// A name of their own choosing, which Steam has to be asked about.
    Name(String),
}

/// Reads a profile's address, the number in it, or the name the user gave it.
pub(crate) fn read(typed: &str) -> Option<Account> {
    let typed = typed.trim();
    let is_name = |name: &str| {
        let fits = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
        (2..=32).contains(&name.len()) && name.bytes().all(fits)
    };
    if is_id(typed) {
        return Some(Account::Id(typed.into()));
    }
    if is_name(typed) && !typed.bytes().all(|b| b.is_ascii_digit()) {
        return Some(Account::Name(typed.into()));
    }
    let has_scheme = typed.contains("://");
    let url = Url::parse(&if has_scheme {
        typed.to_string()
    } else {
        format!("https://{typed}")
    });
    let url = url.ok()?;
    if !matches!(
        url.host_str()?,
        "steamcommunity.com" | "www.steamcommunity.com"
    ) {
        return None;
    }
    let mut parts = url.path_segments()?.filter(|p| !p.is_empty());
    match (parts.next()?, parts.next()?) {
        ("profiles", id) if is_id(id) => Some(Account::Id(id.into())),
        ("id", name) if is_name(name) => Some(Account::Name(name.into())),
        _ => None,
    }
}

/// What stays of the sessions that were kept when only the accounts that were typed like this are left. None: nothing. One that is
/// called by a name can be any of them, so then all of it does.
pub fn left(mut kept: Value, typed: &[String]) -> Option<Value> {
    let left: Vec<_> = typed.iter().filter_map(|typed| read(typed)).collect();
    if left.is_empty() {
        return None;
    }
    let is_id = |one: &Account| matches!(one, Account::Id(_));
    if left.iter().all(is_id) {
        let is_left = |of: &Value| {
            let of = of["account"].as_str().unwrap_or_default();
            left.contains(&Account::Id(of.into()))
        };
        kept["sessions"].as_array_mut()?.retain(is_left);
    }
    Some(kept)
}

/// Where the browser comes back to: Steam sends no `state` of its own, so it is in the address.
fn back(ticket: &Ticket) -> String {
    let state: String = byte_serialize(ticket.state.as_bytes()).collect();
    format!("{}?state={state}", ticket.back)
}

pub fn page(ticket: &Ticket) -> Result<String, String> {
    let back = back(ticket);
    let url = Url::parse(&ticket.back).map_err(|_| "This address can't be used.")?;
    let realm = format!("{}/", url.origin().ascii_serialization());
    let all = [
        ("openid.ns", NS),
        ("openid.mode", "checkid_setup"),
        ("openid.return_to", &back),
        ("openid.realm", &realm),
        ("openid.identity", ANYONE),
        ("openid.claimed_id", ANYONE),
    ];
    let url = Url::parse_with_params(PAGE, all);
    url.map(String::from)
        .map_err(|_| "This address can't be used.".into())
}

/// Whose account an answer is about, when it is one to what was asked. Anybody can write such an answer: Steam is still to be asked.
fn claimed(ticket: &Ticket, answer: &[(String, String)]) -> Result<String, &'static str> {
    const NOT_OURS: &str = "Steam response didn't match this sign-in. Start again.";
    let one = |name: &str| {
        let found = answer.iter().find(|(n, _)| n == name);
        found.map(|(_, value)| value.as_str())
    };
    // Which of the two would be signed?
    let is_twice = |name: &&str| answer.iter().filter(|(n, _)| n == name).count() > 1;
    if NAMES.iter().any(is_twice) {
        return Err(NOT_OURS);
    }
    if one("openid.mode") == Some("cancel") {
        return Err("Steam sign-in cancelled. Sign in again to connect.");
    }
    let signed: Vec<_> = one("openid.signed")
        .unwrap_or_default()
        .split(',')
        .collect();
    let id = one("openid.claimed_id").and_then(|id| id.strip_prefix(CLAIMED));
    let is_ours = one("openid.mode") == Some("id_res")
        && one("openid.ns") == Some(NS)
        && one("openid.op_endpoint") == Some(PAGE)
        && one("openid.return_to") == Some(&back(ticket))
        && one("openid.identity").is_some()
        && one("openid.identity") == one("openid.claimed_id")
        && SIGNED.iter().all(|name| signed.contains(name));
    let id = id.filter(|id| is_ours && is_id(id));
    id.map(str::to_string).ok_or(NOT_OURS)
}

/// The number of the account that signed in, once Steam says that the answer is its own.
pub async fn confirm(ticket: &Ticket, answer: &[(String, String)]) -> Result<String, &'static str> {
    let id = claimed(ticket, answer)?;
    let own = answer.iter().filter(|(n, _)| NAMES.contains(&n.as_str()));
    let form: Vec<_> = own
        .map(|(name, value)| match name.as_str() {
            "openid.mode" => ("openid.mode", "check_authentication"),
            name => (name, value.as_str()),
        })
        .collect();
    let said = send("Steam", PAGE, &form, Pace::Person).await;
    let said = said.map_err(|_| "Steam can't be reached. Sign in again.")?;
    let body = String::from_utf8_lossy(&said.body);
    let is_valid = said.status == 200 && body.lines().any(|line| line.trim() == "is_valid:true");
    is_valid
        .then_some(id)
        .ok_or("Steam didn't confirm the sign-in. Try again.")
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "76561197960287930";

    #[test]
    fn an_account_is_read_from_all_that_people_paste() {
        let id = Some(Account::Id(ID.into()));
        let name = |n: &str| Some(Account::Name(n.into()));
        for (typed, is) in [
            (ID, &id),
            (
                "https://steamcommunity.com/profiles/76561197960287930/",
                &id,
            ),
            ("steamcommunity.com/profiles/76561197960287930", &id),
            (
                "https://steamcommunity.com/id/Some-One/games",
                &name("Some-One"),
            ),
            ("someone", &name("someone")),
            ("https://steamcommunity.com.evil.example/id/someone", &None),
            ("https://evil.example/profiles/76561197960287930", &None),
            ("76561197960265728", &None),
            ("123", &None),
            ("", &None),
        ] {
            assert_eq!(&read(typed), is, "{typed}");
        }
    }

    #[test]
    fn an_answer_that_is_not_to_this_sign_in_is_refused_before_steam_is_asked() {
        let ticket = Ticket {
            back: "http://127.0.0.1:1/sign-in/back".into(),
            state: "s1".into(),
            verifier: String::new(),
        };
        let claim = format!("{CLAIMED}{ID}");
        let good: Vec<(String, String)> = [
            ("openid.ns", NS),
            ("openid.mode", "id_res"),
            ("openid.op_endpoint", PAGE),
            ("openid.claimed_id", &claim),
            ("openid.identity", &claim),
            (
                "openid.return_to",
                "http://127.0.0.1:1/sign-in/back?state=s1",
            ),
            ("openid.signed", &SIGNED.join(",")),
        ]
        .map(|(n, v)| (n.to_string(), v.to_string()))
        .to_vec();
        assert_eq!(claimed(&ticket, &good).as_deref(), Ok(ID));
        let other = "https://steamcommunity.com/openid/id/76561197960287931";
        for (name, value) in [
            (
                "openid.return_to",
                "http://127.0.0.1:1/sign-in/back?state=s2",
            ),
            ("openid.op_endpoint", "https://evil.example/openid/login"),
            ("openid.identity", other),
            ("openid.mode", "check_authentication"),
            ("openid.signed", "claimed_id"),
        ] {
            let mut bad = good.clone();
            for one in bad.iter_mut().filter(|(n, _)| n == name) {
                one.1 = value.into();
            }
            assert!(claimed(&ticket, &bad).is_err(), "{name}");
        }
        let nonce = |value: &str| ("openid.response_nonce".to_string(), value.to_string());
        let noted = [good.clone(), vec![nonce("1"), nonce("2")]].concat();
        assert!(claimed(&ticket, &noted).is_err());
        let twice = [good, vec![("openid.claimed_id".into(), other.into())]].concat();
        assert!(claimed(&ticket, &twice).is_err());
    }

    #[test]
    fn what_was_played_stays_only_for_the_accounts_that_are_left() {
        let other = "76561197960287931";
        let kept = serde_json::json!({ "sessions": [{ "account": ID }, { "account": other }] });
        let count = |typed: &[&str]| {
            let typed: Vec<_> = typed.iter().map(|t| (*t).to_string()).collect();
            left(kept.clone(), &typed).map(|kept| kept["sessions"].as_array().map_or(0, Vec::len))
        };
        assert_eq!((count(&[]), count(&[""])), (None, None));
        assert_eq!(count(&[other]), Some(1));
        assert_eq!(count(&[other, "someone"]), Some(2), "it can be either");
    }
}
