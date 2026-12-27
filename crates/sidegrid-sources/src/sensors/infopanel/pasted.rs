//! What somebody pastes to connect InfoPanel 2: the link that it prints when it is started from a terminal, or a token of its own kind.
use crate::connection::Secret;
use reqwest::Url;

const NO_LINK: &str = "This is no link of InfoPanel 2. Copy the whole line that begins with https:// and has #engine= in it.";
const ELSEWHERE: &str = "This link leads to another place than this PC. Sidegrid gives InfoPanel's key only to InfoPanel on this PC.";
const A_CODE: &str = "This link is for the editor and works only there. Start InfoPanel from a terminal, and copy the link that it prints.";
/// What a token that stays begins with.
const STAYS: &str = "ipi_";

pub struct Pasted {
    /// None: only a token was pasted.
    pub port: Option<u16>,
    pub token: Secret,
}

impl Pasted {
    /// A token that only reads, or one that stays. Any other is good for everything until InfoPanel ends.
    pub fn stays(&self) -> bool {
        self.token.expose().starts_with(STAYS)
    }

    /// Why it is none is said without what was pasted.
    pub fn read(text: &str) -> Result<Self, String> {
        // A terminal breaks a long line, and that is copied too.
        let text: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        if is_token(&text) {
            return Ok(Self {
                port: None,
                token: Secret::new(text),
            });
        }
        let link = Url::parse(&text).map_err(|_| NO_LINK)?;
        let fragment = link.fragment().unwrap_or_default().as_bytes();
        let part = |name: &str| {
            let mut all = url::form_urlencoded::parse(fragment);
            all.find_map(|(key, value)| (key == name).then(|| value.into_owned()))
        };
        // `<editor>/#engine=http://127.0.0.1:<port>&token=<token>`, or InfoPanel's own `/auth/<token>` and `/#token=<token>`.
        let engine = match part("engine") {
            Some(engine) => Url::parse(&engine).map_err(|_| NO_LINK)?,
            None => link.clone(),
        };
        let own = link.path().strip_prefix("/auth/").map(str::to_string);
        let token = part("token").or(own).filter(|token| is_token(token));
        let has_code = part("code").is_some();
        if token.is_none() && !has_code {
            return Err(NO_LINK.into());
        }
        let port = port_here(&engine).ok_or(ELSEWHERE)?;
        let token = token.ok_or(A_CODE)?;
        Ok(Self {
            port: Some(port),
            token: Secret::new(token),
        })
    }
}

fn is_token(text: &str) -> bool {
    let is_letter = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_');
    (1..=256).contains(&text.len()) && text.bytes().all(is_letter)
}

/// The port of an address on this PC. None for any other: InfoPanel 2 only ever listens at 127.0.0.1.
fn port_here(engine: &Url) -> Option<u16> {
    let is_here = matches!(engine.host_str(), Some("127.0.0.1" | "localhost"));
    let is_plain =
        engine.scheme() == "http" && engine.username().is_empty() && engine.password().is_none();
    engine.port().filter(|_| is_here && is_plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_another_pc_gets_no_key() {
        let read = |text: &str| Pasted::read(text).map(|p| (p.port, p.token.expose().to_string()));
        let own = |port| Ok((Some(port), "key-1_a".to_string()));
        // As it is copied out of a terminal that broke the line.
        let link = "https://editor.example/#engine=http://127.0.0.1:7628&tok\r\nen=key-1_a";
        assert_eq!(read(link), own(7628));
        assert_eq!(read("http://127.0.0.1:7628/auth/key-1_a"), own(7628));
        assert_eq!(read("http://localhost:7628/#token=key-1_a"), own(7628));
        assert_eq!(read(" ipi_a "), Ok((None, "ipi_a".into())));
        for elsewhere in [
            "https://editor.example/#engine=http://192.168.1.20:7628&token=key-1_a",
            "https://editor.example/#engine=http://127.0.0.1:7628@pc.example:80&token=key-1_a",
            "https://editor.example/#engine=http://127.0.0.1.pc.example:7628&token=key-1_a",
            "http://pc.example:7628/auth/key-1_a",
        ] {
            assert_eq!(read(elsewhere), Err(ELSEWHERE.into()), "{elsewhere}");
        }
        let code = "https://editor.example/#engine=http://127.0.0.1:7628&code=key-1_a";
        assert_eq!(read(code), Err(A_CODE.into()));
        assert_eq!(read("https:// not a link"), Err(NO_LINK.into()));
    }
}
