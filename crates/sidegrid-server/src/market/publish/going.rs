//! The sending itself, and how what was sent stands afterwards.
use super::*;

impl Sender {
    /// What Themely has of this package.
    pub(super) async fn standing(
        &self,
        token: &Secret,
        id: &str,
        version: &str,
    ) -> Result<Value, Not> {
        let path = format!("{PACKAGES}/{id}?version={version}");
        let said = ask::any(&path, asked(token, Pace::Person)).await?;
        match said.status {
            200 => Ok(said.json()["package"].take()),
            _ if ask::is_no_token(&said) => Err(self.over(token)),
            status => Err(self.why_not(status, &said.json(), id)),
        }
    }

    /// Why Themely doesn't take it, for the user.
    pub(super) fn why_not(&self, status: u16, answer: &Value, id: &str) -> Not {
        let error = &answer["error"];
        let say = match error["code"].as_str().unwrap_or_default() {
            "namespace_denied" => format!(
                "{id} belongs to somebody else on Themely, or its name begins with another publisher than yours. Choose another name."
            ),
            "too_large" => "Themely takes packages of 8 MB at most. Use smaller pictures.".into(),
            "invalid_package" if answer["report"]["issues"].is_array() => {
                return refused(answer).into();
            }
            _ => match error["message"].as_str().map(line) {
                Some(why) if !why.is_empty() && status < 500 => {
                    format!("Themely didn't take it: {why}")
                }
                _ => return Not::Away(format!("HTTP {status}")),
            },
        };
        Not::Say(say)
    }

    /// Asks how what was sent stands now, and keeps it.
    pub(super) async fn look_again(
        &self,
        id: String,
        own: Last,
        token: &Secret,
    ) -> Result<(), Not> {
        // It is what Themely said, and becomes a part of an address.
        if !is_name(&own.submission) {
            return Ok(());
        }
        let path = format!("{SUBMISSIONS}/{}", own.submission);
        let said = ask::any(&path, asked(token, Pace::Own)).await?;
        if ask::is_no_token(&said) {
            return Err(self.over(token));
        }
        // It can be of another account.
        if said.status != 200 {
            return Ok(());
        }
        let submission = said.json()["submission"].take();
        self.with_store(move |store| {
            sent::change(store, |list| {
                let last = list.packages.get_mut(&id).and_then(|own| own.last.as_mut());
                if let Some(last) = last.filter(|last| last.submission == own.submission) {
                    learn(last, &submission);
                }
            })
        })
        .await
    }
}

impl Shop {
    /// Sends what was looked at, and nothing else. Gives how it stands, as `WireSent`.
    pub async fn send(&self, look: &str, changes: &str, is_mine: bool) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        let sender = &self.sender;
        let _one = sender.sending.lock().await;
        let token = sender.token()?;
        let draft = lock(&sender.now).draft.clone();
        let draft = draft.filter(|own| own.look == look).ok_or(Not::Missing)?;
        if draft.stops {
            let say =
                "Themely takes no theme that the checker has a warning for. Mend those first.";
            return Err(Not::Say(say.into()));
        }
        if draft.is_of_others && !is_mine {
            let say = "Say first that you made the pictures and fonts in it, or may share them.";
            return Err(Not::Say(say.into()));
        }
        let texts = [("changelog", changes)];
        let file = ("file", draft.bytes.as_slice());
        let said = ask::file(SUBMISSIONS, &token, file, &texts).await;
        let said = said.map_err(|why| match why {
            Not::Away(why) => {
                log::say(&format!("a package didn't get to Themely: {why}"));
                Not::Say(LOST.into())
            }
            why => why,
        })?;
        let mut answer = said.json();
        if said.status != 202 {
            if ask::is_no_token(&said) {
                return Err(sender.over(&token));
            }
            return Err(sender.why_not(said.status, &answer, &draft.id));
        }
        let submission = answer["submission"].take();
        let name = submission["id"].as_str().filter(|name| is_name(name));
        let mut last = Last {
            version: draft.version.clone(),
            submission: name.unwrap_or_default().into(),
            at: clock::millis(),
            state: "checking".into(),
            why: None,
            product_url: None,
            edit_url: None,
        };
        learn(&mut last, &submission);
        let own = Own {
            title: draft.title.clone(),
            last: Some(last.clone()),
            ..Own::default()
        };
        let told = told_of(&draft.id, &own).ok_or(Not::Failed)?;
        log::say(&format!(
            "{} {} was sent to Themely",
            draft.id, draft.version
        ));
        let id = draft.id;
        let kept = sender.with_store(move |store| {
            sent::change(store, |list| {
                if let Some(own) = list.packages.get_mut(&id) {
                    own.last = Some(last);
                }
            })
        });
        if kept.await.is_err() {
            // It is there all the same, and its names were written before.
            log::say("what was sent to Themely can't be written down");
        }
        Ok(told)
    }

    /// The last version of all that was sent, as `WireSentAll`. `is_now`: Themely is asked, when somebody is signed in.
    pub async fn sent(&self, is_now: bool) -> Result<Value, Not> {
        let sender = &self.sender;
        let read = || sender.with_store(|store| store.within(sent::read));
        let mut say = None;
        let token = lock(&sender.now).token.clone();
        if let Some(token) = token.filter(|_| is_now && self.is_on) {
            for (id, own) in read().await?.packages {
                let is_over = |last: &Last| matches!(last.state.as_str(), "refused" | "pulled");
                let Some(last) = own.last.filter(|last| !is_over(last)) else {
                    continue;
                };
                if let Err(why) = sender.look_again(id, last, &token).await {
                    say = Some(why.to_string());
                    break;
                }
            }
        }
        // What everybody can get is live, whoever is signed in.
        let seen = self.kept().await;
        let is_live = |id: &str, version: &str| {
            let own = seen.as_ref().and_then(|seen| seen.catalog.package(id));
            own.is_some_and(|own| own.versions.iter().any(|one| one.version == version))
        };
        let list = read().await?;
        let mut all: Vec<Value> = list
            .packages
            .iter()
            .filter_map(|(id, own)| {
                let mut told = told_of(id, own)?;
                let version = told["version"].as_str().unwrap_or_default();
                if told["state"] != "pulled" && is_live(id, version) {
                    told["state"] = "live".into();
                }
                Some(told)
            })
            .collect();
        all.sort_by_key(|own| std::cmp::Reverse(own["at"].as_u64()));
        let mut told = json!({ "sent": all });
        if let Some(say) = say {
            told["say"] = say.into();
        }
        Ok(told)
    }
}
