//! What a service with an account is asked, with a key in the address, a header or a form. Such a request follows no redirect, so
//! what is in it goes nowhere else. An answer of 400 to 499 is no failure here: who asked knows what it means.
use super::{Fail, Held, Left, Net, Pace, Reach, asked_to_wait, not_allowed, not_sent, read};
use reqwest::header::HeaderValue;
use serde_json::Value;
use std::time::Duration;
use tokio::time::Instant;
use url::Url;
use url::form_urlencoded::Serializer;

/// No `Debug`: there is a key in it.
pub struct Ask<'a> {
    pub url: Url,
    pub headers: &'a [(&'static str, &'a str)],
    /// Sent as a form. Without it nothing is sent, only asked.
    pub form: Option<&'a [(&'a str, &'a str)]>,
    pub pace: Pace,
    /// The most bytes an answer may have.
    pub largest: usize,
    /// Not sent any more when its turn comes later than this: whoever asks would be gone before the answer.
    pub by: Option<Instant>,
}

/// No `Debug`: it can be a new key.
pub struct Said {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Said {
    /// Null when it is no JSON.
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_default()
    }
}

impl Net {
    pub async fn service(&self, ask: &Ask<'_>) -> Result<Said, Fail> {
        self.rule(&ask.url, Reach::Public)?;
        self.in_turn(&ask.url, ask.pace, self.send(ask)).await
    }

    async fn send(&self, ask: &Ask<'_>) -> Result<Said, (Fail, Held)> {
        let failed = |why: String| (Fail::Error(why), Held::default());
        if ask.by.is_some_and(|by| Instant::now() > by) {
            let left = Left {
                time: Duration::from_secs(1),
                asked: false,
            };
            return Err((Fail::Wait(left), Held::default()));
        }
        let target = self.target(&ask.url);
        let reach = Reach::Public;
        self.allow(&target, reach).await.map_err(not_allowed)?;
        let mut request = match ask.form {
            None => self.client.get(target),
            Some(form) => {
                let form = Serializer::new(String::new()).extend_pairs(form).finish();
                let kind = "application/x-www-form-urlencoded";
                self.client
                    .post(target)
                    .header("Content-Type", kind)
                    .body(form)
            }
        };
        for (name, value) in ask.headers {
            let value = HeaderValue::from_str(value);
            let mut value = value.map_err(|_| failed("the request failed".into()))?;
            value.set_sensitive(true);
            request = request.header(*name, value);
        }
        let mut response = request.send().await.map_err(not_sent)?;
        let status = response.status().as_u16();
        let after = response.headers().get("retry-after");
        let after = after.and_then(|v| v.to_str().ok());
        match status {
            200..=299 | 400..=428 | 430..=499 => {
                let body = read(&mut response, ask.largest).await?;
                Ok(Said { status, body })
            }
            429 | 503 => Err(asked_to_wait(status, after)),
            300..=399 => Err(failed("it redirects to another host".into())),
            _ => Err(failed(format!("HTTP {status}"))),
        }
    }
}
