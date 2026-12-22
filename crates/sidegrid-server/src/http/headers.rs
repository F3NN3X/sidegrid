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
