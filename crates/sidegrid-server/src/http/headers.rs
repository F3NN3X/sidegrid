//! The headers of every answer. No other origin is ever allowed to read one.
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::Response;

/// No other page may load any of it, not even as a picture or a script.
const SAME_ORIGIN: HeaderName = HeaderName::from_static("cross-origin-resource-policy");

/// What a page of ours may load and reach: this server, and nothing else.
macro_rules! policy {
    ($styles:literal) => {
        concat!(
            "default-src 'none'; script-src 'self'; style-src ",
            $styles,
            "; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; media-src 'self' blob:; \
             base-uri 'none'; form-action 'none'"
        )
    };
}
/// A display's page sets its styles one property at a time, so no style in its text ever counts.
const POLICY: &str = policy!("'self'");
/// Nobody else may put it in a frame: a click on the studio must not be one meant for something else.
const POLICY_UNFRAMED: &str = concat!(
    policy!("'self' 'unsafe-inline'"),
    "; frame-ancestors 'self'"
);

/// The worker that runs the scripts of themes and widgets: scripts of strangers, each shut in a sandbox. It is handed all it needs, so it may load
/// nothing and reach nobody. The sandbox is WebAssembly, which no page of ours may run itself.
const POLICY_WORKER: &str = "default-src 'none'; connect-src 'none'; script-src 'wasm-unsafe-eval'; base-uri 'none'; form-action 'none'";

/// What an answer is, as far as its headers care.
pub enum Kind {
    Page,
    /// Another program may show it in a frame, as a display's page may be.
    Framed,
    Worker,
}

/// Lets a page of ours have frames: any page by https, and these. They are origins, so nothing in them ends what is said here.
pub fn put_frames(answer: &mut Response, frames: &[String]) {
    let headers = answer.headers_mut();
    let policy = headers.get(header::CONTENT_SECURITY_POLICY);
    let policy = policy.and_then(|policy| policy.to_str().ok());
    let policy = format!(
        "{}; frame-src https: {}",
        policy.unwrap_or_default(),
        frames.join(" ")
    );
    if let Ok(policy) = HeaderValue::try_from(policy.trim_end()) {
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
}

/// Lets a page of ours reach this place too, which is an origin.
pub fn put_reach(answer: &mut Response, place: &str) {
    let headers = answer.headers_mut();
    let policy = headers.get(header::CONTENT_SECURITY_POLICY);
    let policy = policy.and_then(|policy| policy.to_str().ok());
    let own = "connect-src 'self'";
    let policy = policy.map(|policy| policy.replace(own, &format!("{own} {place}")));
    if let Some(Ok(policy)) = policy.map(HeaderValue::try_from) {
        headers.insert(header::CONTENT_SECURITY_POLICY, policy);
    }
}

pub fn put(answer: &mut Response, kind: Kind) {
    let policy = match kind {
        Kind::Framed => POLICY,
        Kind::Page => POLICY_UNFRAMED,
        Kind::Worker => POLICY_WORKER,
    };
    let headers = answer.headers_mut();
    for (name, value) in [
        (header::CONTENT_SECURITY_POLICY, policy),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (SAME_ORIGIN, "same-origin"),
    ] {
        headers.insert(name, HeaderValue::from_static(value));
    }
    headers
        .entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
}
