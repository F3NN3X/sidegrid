//! Text that a host packed with gzip: a forecast or a calendar comes in about a tenth of the bytes. What came is under the limit
//! already, and what is in it is held to the same one, because gzip can make a thousand bytes of one.
use super::{Fail, Held, TOO_LARGE};
use flate2::bufread::GzDecoder;
use reqwest::header::HeaderValue;
use std::io::Read;

/// Above this many packed bytes it is unpacked on a thread that may wait.
const LONG: usize = 64 * 1024;
const FAILED: &str = "the request failed";

/// How a stream of gzip begins.
const BEGIN: [u8; 2] = [0x1f, 0x8b];

/// The body as it was before the host packed it. `encoding` is every `Content-Encoding` that the answer has. Some hosts name one that
/// isn't true of plain text, so whatever isn't gzip goes on as it came: who reads it refuses what it can't read.
pub(super) async fn unpacked(
    body: Vec<u8>,
    encoding: &[HeaderValue],
    largest: usize,
) -> Result<Vec<u8>, (Fail, Held)> {
    let failed = |why: &str| (Fail::Error(why.to_string()), Held::default());
    let is = |one: &HeaderValue, name: &str| one.as_bytes().eq_ignore_ascii_case(name.as_bytes());
    let is_packed = matches!(encoding, [one] if is(one, "gzip") || is(one, "x-gzip"));
    if !is_packed || body.is_empty() {
        return Ok(body);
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
/// Several streams in a row are one text. What follows them, such as a line break that a script on the host adds, is left out.
fn unpack(body: &[u8], largest: usize) -> Result<Vec<u8>, &'static str> {
    let (mut all, mut rest) = (Vec::new(), body);
    loop {
        let mut one = GzDecoder::new(rest);
        let left = (largest - all.len()) as u64 + 1;
        one.by_ref()
            .take(left)
            .read_to_end(&mut all)
            .map_err(|_| FAILED)?;
        if all.len() > largest {
            return Err(TOO_LARGE);
        }
        rest = one.into_inner();
        if !rest.starts_with(&BEGIN) {
            return Ok(all);
        }
    }
}

/// What `If-None-Match` says for a kept tag. Apache ends the tag of a packed answer in `-gzip` and may not know it with that end when
/// it comes back; `If-Modified-Since` counts for nothing beside a tag, so the whole would come each time. So it hears both.
pub(super) fn known_tags(etag: &str) -> String {
    match etag.strip_suffix("-gzip\"") {
        Some(bare) => format!("{etag}, {bare}\""),
        None => etag.to_string(),
    }
}
