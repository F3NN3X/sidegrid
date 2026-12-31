//! Text that a host packed with gzip: a forecast or a calendar comes in about a tenth of the bytes. What came is under the limit
//! already, and what is in it is held to the same one, because gzip can make a thousand bytes of one.
use super::{Fail, Held, TOO_LARGE};
use flate2::read::MultiGzDecoder;
use reqwest::header::HeaderValue;
use std::io::Read;

/// Above this many packed bytes it is unpacked on a thread that may wait.
const LONG: usize = 64 * 1024;
const FAILED: &str = "the request failed";

/// The body as it was before the host packed it. `encoding` is every `Content-Encoding` that the answer has.
pub(super) async fn unpacked(
    body: Vec<u8>,
    encoding: &[HeaderValue],
    largest: usize,
) -> Result<Vec<u8>, (Fail, Held)> {
    let failed = |why: &str| (Fail::Error(why.to_string()), Held::default());
    let is = |one: &HeaderValue, name: &str| one.as_bytes().eq_ignore_ascii_case(name.as_bytes());
    match encoding {
        [] => return Ok(body),
        [one] if is(one, "identity") => return Ok(body),
        [one] if is(one, "gzip") || is(one, "x-gzip") => {}
        _ => return Err(failed(FAILED)),
    }
    let done = if body.len() > LONG {
        let task = tokio::task::spawn_blocking(move || unpack(&body, largest));
        task.await.unwrap_or(Err(FAILED))
    } else {
        unpack(&body, largest)
    };
    done.map_err(failed)
}

/// No more than one byte past the limit is ever unpacked. One that is cut off or damaged is a failure, not a shorter body.
fn unpack(body: &[u8], largest: usize) -> Result<Vec<u8>, &'static str> {
    let mut all = Vec::new();
    MultiGzDecoder::new(body)
        .take(largest as u64 + 1)
        .read_to_end(&mut all)
        .map_err(|_| FAILED)?;
    if all.len() > largest {
        return Err(TOO_LARGE);
    }
    Ok(all)
}

/// What `If-None-Match` says for a kept tag. Apache ends the tag of a packed answer in `-gzip` and may not know it with that end when
/// it comes back; `If-Modified-Since` counts for nothing beside a tag, so the whole would come each time. So it hears both.
pub(super) fn known_tags(etag: &str) -> String {
    match etag.strip_suffix("-gzip\"") {
        Some(bare) => format!("{etag}, {bare}\""),
        None => etag.to_string(),
    }
}
