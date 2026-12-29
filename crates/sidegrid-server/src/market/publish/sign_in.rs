//! The sign-in that can send packages, and who that is.
use super::*;
use std::sync::Weak;

/// Who is signed in, as Themely says it.
#[derive(Clone, Default)]
pub(super) struct Who {
    pub(super) publisher: Option<String>,
    pub(super) is_author: bool,
}

/// The same while the code isn't typed in yet.
pub(super) struct Waits {
    pub(super) code: String,
    pub(super) page: String,
    pub(super) until: Instant,
    pub(super) until_clock: u64,
}

impl Sender {
    pub(super) async fn sign_in(self: &Arc<Self>) -> Result<(), Not> {
        let number = {
            let mut now = lock(&self.now);
            now.number += 1;
            (now.waits, now.said) = (None, None);
            now.number
        };
        let code = Code::get(&WISH).await?;
        {
            let mut now = lock(&self.now);
            if now.number != number {
                return Ok(());
            }
            now.waits = Some(Waits {
                code: code.code.clone(),
                page: code.page.clone(),
                until: Instant::now() + code.lasts,
                until_clock: clock::millis() + code.lasts.as_millis() as u64,
            });
        }
        let own = Arc::clone(self);
        tokio::spawn(async move { own.until_typed_in(number, code).await });
        Ok(())
    }

    pub(super) async fn until_typed_in(self: Arc<Self>, number: u64, code: Code) {
        let mut every = code.every;
        let (token, why) = loop {
            tokio::time::sleep(every).await;
            let until = {
                let now = lock(&self.now);
                let own = now.waits.as_ref().filter(|_| now.number == number);
                own.map(|own| own.until)
            };
            let Some(until) = until else { return };
            if until <= Instant::now() {
                break (None, Some(LATE));
            }
            match code.asked().await {
                Asked::Waiting => {}
                Asked::Slower => every += Duration::from_secs(5),
                Asked::Over(why) => break (None, Some(why)),
                Asked::Done(token, lasts) => break (Some((token, lasts)), None),
            }
        };
        {
            let mut now = lock(&self.now);
            // Ended, or begun anew: this one counts no more.
            if now.number != number {
                return;
            }
            now.waits = None;
            now.said = why.map(str::to_string);
            if let Some((token, lasts)) = &token {
                let lasts = lasts.map_or(LONGEST_SIGN_IN, |own| own.min(LONGEST_SIGN_IN));
                now.over = clock::millis() + lasts.as_millis() as u64;
                (now.token, now.who, now.draft) = (Some(token.clone()), None, None);
                tokio::spawn(Self::end_in_time(Arc::downgrade(&self), number, lasts));
            }
        }
        if let Some((token, _)) = token {
            self.look_who(&token, Pace::Own).await;
        }
    }

    /// Forgets this sign-in when its time is over, also when nobody asks for it any more.
    async fn end_in_time(own: Weak<Self>, number: u64, lasts: Duration) {
        tokio::time::sleep(lasts).await;
        if let Some(own) = own.upgrade()
            && lock(&own.now).number == number
        {
            own.end(Some(OVER));
        }
    }

    /// Asks Themely who is signed in. Why not is said where that is told.
    pub(super) async fn look_who(&self, token: &Secret, pace: Pace) {
        let who = match ask::any(AUTHOR, asked(token, pace)).await {
            Ok(said) if said.status == 200 => {
                let own = said.json()["author"].take();
                let publisher = own["publisherName"].as_str();
                // What would be no name of a package is none to send one by.
                let publisher = publisher.filter(|own| is_package(&format!("{own}.a")));
                Ok(Who {
                    publisher: publisher.map(str::to_string),
                    is_author: own.is_object(),
                })
            }
            Ok(said) if said.status == 403 && code_of(&said) == "insufficient_scope" => {
                Ok(Who::default())
            }
            Ok(said) if ask::is_no_token(&said) => {
                self.over(token);
                return;
            }
            Ok(said) => Err(Not::Away(format!("HTTP {}", said.status))),
            Err(why) => Err(why),
        };
        let mut now = lock(&self.now);
        if now.token.as_ref() != Some(token) {
            return;
        }
        match who {
            Ok(who) => (now.who, now.said) = (Some(who), None),
            Err(why) => now.said = Some(why.to_string()),
        }
    }
}
