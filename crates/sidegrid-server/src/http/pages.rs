//! The built pages and what they load: in a release build from the program itself, in a debug build from `dist/`.
use super::answer::{Answer, Wrong};
use super::table::is_this_pc;
use super::{Shared, guard};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::IntoResponse;
use std::borrow::Cow;
use std::net::SocketAddr;
use std::sync::Arc;

/// Their names change with what is in them, so a browser can keep them.
const HASHED: &str = "assets/";
const YEAR: &str = "public, max-age=31536000, immutable";

#[cfg(not(debug_assertions))]
fn built(name: &str) -> Option<Cow<'static, [u8]>> {
    const PAGES: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/pages.rs"));
    let found = PAGES.iter().find(|(n, _)| *n == name);
    found.map(|(_, bytes)| Cow::Borrowed(*bytes))
}

#[cfg(debug_assertions)]
fn built(name: &str) -> Option<Cow<'static, [u8]>> {
    let dist = concat!(env!("CARGO_MANIFEST_DIR"), "/../../dist");
    let file = std::path::Path::new(dist).join(name);
    std::fs::read(file).ok().map(Cow::Owned)
}

pub fn is_api(path: &str) -> bool {
    path == "/api" || path.starts_with("/api/")
}

/// The files a page runs beside itself, in a folder of their own (vite.config.ts).
pub fn is_worker(path: &str) -> bool {
    path.starts_with("/assets/worker/")
}

/// Whether it is a file that a page loads, and no page: those have no point in their name.
pub fn is_part(path: &str) -> bool {
    let last = path.rsplit('/').next().unwrap_or_default();
    !is_api(path) && last.contains('.') && !last.ends_with(".html")
}

pub fn is_studio(path: &str) -> bool {
    path == "/studio" || path.starts_with("/studio/")
}

/// Whether each part of the path is a plain name, so it cannot lead out of the folder.
pub(super) fn is_plain(name: &str) -> bool {
    name.split('/').all(|part| {
        let fits = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
        !part.is_empty() && !part.starts_with('.') && part.chars().all(fits)
    })
}

pub(super) fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        _ => "application/octet-stream",
    }
}

/// A file a page loads, or the page itself: the studio's below `/studio`, and a display's anywhere else. The studio has a name of its
/// own, on this PC only, and a display's page has none of it. By another name `/studio` is the page of another PC that edits, which asks
/// for a code first, and is only there while the user lets one.
pub async fn page(
    State(shared): State<Arc<Shared>>,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    uri: Uri,
) -> Answer {
    let path = uri.path();
    if is_api(path) {
        return Err(Wrong::missing());
    }
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    let at_studio = host.is_some_and(guard::is_studio) && is_this_pc(from.ip());
    let is_editor = is_studio(path) && !at_studio;
    if is_editor && !shared.displays.may_edit() {
        let say = "The studio opens in the Sidegrid app. For another PC, switch on \"Other PCs may edit\" there, in Settings under Network.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "studio", say));
    }
    let name = path.trim_start_matches('/');
    if is_part(path) {
        let found = is_plain(name).then(|| built(name)).flatten();
        let body = found.ok_or_else(Wrong::missing)?;
        let hashed = name.starts_with(HASHED);
        let headers = [
            (header::CONTENT_TYPE, kind(name)),
            (
                header::CACHE_CONTROL,
                if hashed { YEAR } else { "no-cache" },
            ),
        ];
        return Ok((headers, body.into_owned()).into_response());
    }
    let name = if at_studio {
        "studio/index.html"
    } else if is_editor {
        "editor/index.html"
    } else {
        "screen/index.html"
    };
    let unbuilt = || {
        let say = "The pages are not built. Run npm run build.";
        Wrong::new(StatusCode::SERVICE_UNAVAILABLE, "pages", say)
    };
    let body = built(name).ok_or_else(unbuilt)?;
    Ok(([(header::CONTENT_TYPE, kind(name))], body.into_owned()).into_response())
}
