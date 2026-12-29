//! `/api/web-page`: whether a web page lets itself be shown in a frame, for Edit, where its address is typed. A display never asks this.
use super::answer::{Answer, Wrong, json};
use super::asked;
use axum::http::{StatusCode, Uri};
use serde_json::json as value;
use sidegrid_formats::outside;
use sidegrid_sources::Net;

/// Only an address of the internet is asked, by the same rules as for a picture. Of any other, and when it can't be asked, nothing is known.
pub async fn look(uri: Uri) -> Answer {
    let address = asked(&uri, "address").ok_or_else(Wrong::missing)?;
    let refuses = match (outside::picture(&address), Net::outside()) {
        (Ok(url), Ok(net)) => net.refuses_frames(&url).await.ok().flatten(),
        _ => None,
    };
    let said = refuses.map_or_else(|| value!({}), |refuses| value!({ "refuses": refuses }));
    Ok(json(StatusCode::OK, &said))
}
