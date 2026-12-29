//! `/api/secure`: https for other devices, and the certificate they need for it. `/certificate.crt` is that certificate, for whoever asks:
//! it is no secret, and it proves nothing when it comes over http. Studio says how it is compared.
use super::answer::{Answer, Wrong, json};
use super::{Shared, guard, said};
use crate::listen::{self, Spot};
use crate::secure::{Not, Secure, is_tried_here};
use axum::body::Bytes;
use axum::extract::{Extension, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use sidegrid_formats::types::WireSecureOn;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// On this PC alone nobody needs it, and nothing here reads what isn't http.
pub fn may_come(spot: Spot) -> bool {
    spot.others || is_tried_here()
}

/// Whether a request came by https.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IsSecure(pub bool);

/// A page asks this over https to find out whether its browser trusts the certificate.
pub const HELLO: &str = "/api/secure/hello";

impl From<Not> for Wrong {
    fn from(why: Not) -> Self {
        match why {
            Not::Said(say) => Self::new(StatusCode::CONFLICT, "secure", say),
            Not::Written(why) => why.into(),
        }
    }
}

impl Shared {
    /// Has the certificate fit the addresses this PC has now. To be called now and then, and not from a task.
    pub fn look_at_secure(&self) {
        self.secure.look(&self.given_names());
    }

    fn given_names(&self) -> Vec<String> {
        listen::names_in(self.network().as_ref())
    }

    /// Whether other devices can come by https now.
    pub(super) fn is_secure_offered(&self) -> bool {
        may_come(self.here.door().way.spot) && self.secure.is_on()
    }

    /// Where a page goes that was opened by a name without a point: the certificate isn't good for one of those.
    pub(super) fn secure_place(&self, host: &str) -> Option<String> {
        let name = guard::name_of(host).filter(|name| !name.contains(['.', '[']))?;
        let (place, door) = (format!("{name}.local"), self.here.door());
        let is_there = door.guard.is_ours(&place) && self.is_secure_offered();
        is_there.then(|| format!("https://{place}:{}", door.way.spot.port))
    }
}

/// Does something with the certificate where it holds up no request, and says how it is then.
async fn change<E: Into<Wrong> + Send + 'static>(
    shared: Arc<Shared>,
    work: impl FnOnce(&Secure, &[String]) -> Result<(), E> + Send + 'static,
) -> Answer {
    let own = Arc::clone(&shared);
    let done = tokio::task::spawn_blocking(move || work(&own.secure, &own.given_names())).await;
    done.map_err(|_| Wrong::failed())?.map_err(Into::into)?;
    // The displays that are at http go on to https by themselves when they hear of it.
    let _ = shared.tell().await;
    Ok(json(StatusCode::OK, &shared.secure.told()))
}

pub async fn read(State(shared): App) -> Answer {
    Ok(json(StatusCode::OK, &shared.secure.told()))
}

pub async fn switch(State(shared): App, body: Bytes) -> Answer {
    let WireSecureOn { on } = said(&body)?;
    if !on {
        return change(shared, |secure, _| secure.turn_off()).await;
    }
    change(shared, Secure::turn_on).await
}

/// A new certificate in the place of the one there is.
pub async fn make(State(shared): App) -> Answer {
    change(shared, Secure::make).await
}

pub async fn remove(State(shared): App) -> Answer {
    change(shared, |secure, _| secure.remove()).await
}

pub async fn certificate(State(shared): App) -> Answer {
    let root = shared.secure.root().ok_or_else(Wrong::missing)?;
    // The kind by which a phone takes it for what it is, and not for a file to read.
    Ok(([(header::CONTENT_TYPE, "application/x-x509-ca-cert")], root).into_response())
}

/// Our own page at http is another origin to a browser, and hears this only when it is told that it may. The guard has seen that it is ours.
pub async fn hello(Extension(is): Extension<IsSecure>, headers: HeaderMap) -> Answer {
    if is == IsSecure(false) {
        return Err(Wrong::missing());
    }
    let mut answer = StatusCode::NO_CONTENT.into_response();
    if let Some(origin) = headers.get(header::ORIGIN) {
        let own = answer.headers_mut();
        own.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.clone());
        own.insert(header::VARY, HeaderValue::from_static("Origin"));
    }
    Ok(answer)
}
