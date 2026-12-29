//! What the app asks somebody for a device that speaks SNMP, and who it is to the device then. A plugin says only that it is one, so no
//! maker can have a password typed where it isn't sealed.
use super::typed::LONGEST;
use serde_json::{Map, Value, json};
use sidegrid_sources::snmp::usm::{Seal, Sign};
use sidegrid_sources::snmp::{PORT, User, Who};
use sidegrid_sources::{Connection, Secret};
use url::Url;

const VERSION: &str = "version";
const USER: &str = "user";
const SIGN: &str = "sign";
const PASSWORD: &str = "password";
const SEAL: &str = "seal";
const SEAL_PASSWORD: &str = "seal-password";
const COMMUNITY: &str = "community";

const V3: &str = "3";
const V2C: &str = "2c";
/// Said for what isn't encrypted.
const OPEN: &str = "none";
const SIGNS: [(&str, Sign); 6] = [
    ("SHA-256", Sign::Sha256),
    ("SHA-512", Sign::Sha512),
    ("SHA-384", Sign::Sha384),
    ("SHA-224", Sign::Sha224),
    ("SHA-1", Sign::Sha1),
    ("MD5", Sign::Md5),
];
const SEALS: [(&str, Seal); 4] = [
    ("AES-128", Seal::Aes128),
    ("AES-192", Seal::Aes192),
    ("AES-256", Seal::Aes256),
    ("DES", Seal::Des),
];
/// RFC 3414 has devices take no shorter one.
const SHORTEST: usize = 8;

/// What is asked for, as a plugin would ask for it.
pub fn fields() -> Vec<Value> {
    let choice = |value: &str| match value {
        "MD5" | "DES" => json!({ "value": value, "title": format!("{value} (old)") }),
        _ => json!({ "value": value, "title": value }),
    };
    let signs: Vec<_> = SIGNS.iter().map(|(name, _)| choice(name)).collect();
    let mut seals: Vec<_> = SEALS.iter().map(|(name, _)| choice(name)).collect();
    seals.push(json!({ "value": OPEN, "title": "None" }));
    let all = json!([
        { "type": "choice", "id": VERSION, "title": "Version", "default": V3, "options": [
            { "value": V3, "title": "SNMP v3" }, { "value": V2C, "title": "SNMP v2c (not encrypted)" }] },
        { "type": "text", "id": USER, "title": "User" },
        { "type": "choice", "id": SIGN, "title": "Sign-in method", "default": "SHA-256", "options": signs },
        { "type": "secret", "id": PASSWORD, "title": "Password" },
        { "type": "choice", "id": SEAL, "title": "Encryption", "default": "AES-128", "options": seals,
            "hint": "With None, anyone on your network can read what the device answers." },
        { "type": "secret", "id": SEAL_PASSWORD, "title": "Encryption password" },
        { "type": "secret", "id": COMMUNITY, "title": "Community",
            "hint": "Sent unencrypted, so anyone on your network can read it." },
    ]);
    all.as_array().cloned().unwrap_or_default()
}

/// Which of them are only asked for while another one is this: the field, the other one, and what that is or isn't.
pub fn only_with() -> Value {
    json!([
        { "field": USER, "with": VERSION, "is": [V3] },
        { "field": SIGN, "with": VERSION, "is": [V3] },
        { "field": PASSWORD, "with": VERSION, "is": [V3] },
        { "field": SEAL, "with": VERSION, "is": [V3] },
        { "field": SEAL_PASSWORD, "with": VERSION, "is": [V3] },
        { "field": SEAL_PASSWORD, "with": SEAL, "is": SEALS.map(|(name, _)| name) },
        { "field": COMMUNITY, "with": VERSION, "is": [V2C] },
    ])
}

fn chosen<'a>(fields: &'a Map<String, Value>, name: &str, usual: &'a str) -> &'a str {
    fields.get(name).and_then(Value::as_str).unwrap_or(usual)
}

fn is_v3(fields: &Map<String, Value>) -> bool {
    chosen(fields, VERSION, V3) == V3
}

fn is_sealed(fields: &Map<String, Value>) -> bool {
    chosen(fields, SEAL, SEALS[0].0) != OPEN
}

/// The secrets it can't do without.
pub fn needs(fields: &Map<String, Value>) -> Vec<&'static str> {
    match (is_v3(fields), is_sealed(fields)) {
        (true, true) => vec![PASSWORD, SEAL_PASSWORD],
        (true, false) => vec![PASSWORD],
        (false, _) => vec![COMMUNITY],
    }
}

/// What is wrong with what was typed. `secrets` gives one that was typed now.
pub fn check<'a>(
    fields: &Map<String, Value>,
    secrets: impl Fn(&str) -> Option<&'a Secret>,
) -> Result<(), String> {
    if !is_v3(fields) {
        return Ok(());
    }
    if !fields.contains_key(USER) {
        return Err("Enter the user.".into());
    }
    let is_short = |name: &&str| {
        let typed = secrets(name).map(|secret| secret.expose().len());
        typed.is_some_and(|length| (1..SHORTEST).contains(&length))
    };
    match needs(fields).iter().any(is_short) {
        true => Err("A password for SNMP v3 has at least 8 characters.".into()),
        false => Ok(()),
    }
}

/// `nas.home.example`, `192.168.1.20:1161` or the whole of `snmp://nas:161`, as the whole with its port.
pub fn address(typed: &str) -> Result<String, String> {
    let wrong = || "Enter the name or the address of the device, such as 192.168.1.20.".to_string();
    let typed = typed.trim();
    let typed = typed.strip_prefix("snmp://").unwrap_or(typed);
    // An address of the sixth version is written in brackets when a port can follow.
    let typed = match typed.parse::<std::net::Ipv6Addr>() {
        Ok(ip) => format!("[{ip}]"),
        Err(_) => typed.to_string(),
    };
    // Read as one of the web its name is written as every other. Only the other way it says also a port 80.
    let url = Url::parse(&format!("http://{typed}")).map_err(|_| wrong())?;
    let port = Url::parse(&format!("snmp://{typed}")).map_err(|_| wrong())?;
    let port = port.port().unwrap_or(PORT);
    let is_only_that = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none()
        && url.path() == "/"
        && port != 0;
    let host = url.host_str().filter(|_| is_only_that).ok_or_else(wrong)?;
    let whole = format!("snmp://{host}:{port}");
    match whole.len() > LONGEST {
        true => Err("The address is too long.".into()),
        false => Ok(whole),
    }
}

/// Where it is: the name or address, and the port.
pub fn place(address: &str) -> Option<(String, u16)> {
    let url = Url::parse(address)
        .ok()
        .filter(|url| url.scheme() == "snmp")?;
    Some((url.host_str()?.to_string(), url.port()?))
}

/// Who asks. None: something of it is missing.
pub fn who(connection: &Connection) -> Option<Who> {
    let fields = &connection.fields;
    let secret = |name: &str| connection.secrets.get(name).cloned();
    if !is_v3(fields) {
        return secret(COMMUNITY).map(Who::Community);
    }
    let sign = chosen(fields, SIGN, SIGNS[0].0);
    let (_, sign) = SIGNS.iter().find(|(name, _)| *name == sign)?;
    let seal = match is_sealed(fields) {
        true => {
            let seal = chosen(fields, SEAL, SEALS[0].0);
            let (_, seal) = SEALS.iter().find(|(name, _)| *name == seal)?;
            Some((*seal, secret(SEAL_PASSWORD)?))
        }
        false => None,
    };
    Some(Who::User(User {
        name: fields.get(USER)?.as_str()?.trim().to_string(),
        sign: (*sign, secret(PASSWORD)?),
        seal,
    }))
}

#[test]
fn an_address_is_a_name_with_a_port_and_nothing_else() {
    for (typed, whole) in [
        ("192.168.1.20", "snmp://192.168.1.20:161"),
        (" NAS.local:1161 ", "snmp://nas.local:1161"),
        ("snmp://switch:80/", "snmp://switch:80"),
        ("snmp://192.168.1.20:161", "snmp://192.168.1.20:161"),
        ("fd12::5", "snmp://[fd12::5]:161"),
        ("[fd12::5]:162", "snmp://[fd12::5]:162"),
    ] {
        assert_eq!(address(typed).as_deref(), Ok(whole), "{typed}");
        assert!(place(whole).is_some());
        assert_eq!(super::typed::origin(whole).as_deref(), Some(whole));
    }
    for wrong in [
        "",
        "http://nas",
        "nas:0",
        "nas:70000",
        "nas/x",
        "me@nas",
        "nas?a",
        "a b",
        "nas#a",
    ] {
        assert!(address(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn the_app_asks_for_what_the_formats_keep_free() {
    let all = fields();
    let own: Vec<_> = all
        .iter()
        .filter_map(|field| field["id"].as_str())
        .collect();
    assert_eq!(own, sidegrid_formats::DEVICE_FIELDS);
    let is_secret = |id: &&str| {
        let field = all.iter().find(|field| field["id"] == **id);
        field.is_some_and(|field| field["type"] == "secret")
    };
    let secrets: Vec<_> = own.iter().copied().filter(is_secret).collect();
    assert_eq!(secrets, sidegrid_formats::DEVICE_SECRETS);
    // Everything it says to be chosen is known when it is.
    let secrets = [PASSWORD, SEAL_PASSWORD, COMMUNITY];
    let choices = fields();
    let options = |id: &str| -> Vec<Value> {
        let field = choices.iter().find(|field| field["id"] == id).expect("one");
        let options = field["options"].as_array().expect("some");
        options
            .iter()
            .map(|option| option["value"].clone())
            .collect()
    };
    for (id, value) in [VERSION, SIGN, SEAL]
        .iter()
        .flat_map(|id| options(id).into_iter().map(move |value| (*id, value)))
    {
        let mut connection = Connection::new("nas", "NAS")
            .with_field(USER, "me")
            .with_field(id, value.clone());
        for secret in secrets {
            connection = connection.with_secret(secret, "a long password");
        }
        assert!(who(&connection).is_some(), "{id} {value}");
        for need in needs(&connection.fields) {
            let mut without = connection.clone();
            without.secrets.remove(need);
            assert!(who(&without).is_none(), "{id} {value} without {need}");
        }
    }
}
