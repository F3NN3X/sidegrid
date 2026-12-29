//! The sending itself, and how what was sent stands afterwards.
use super::*;

impl Draft {
    /// As the list of what was sent has it, from now on.
    fn as_sent(&self, state: &str) -> Last {
        Last {
            version: self.version.clone(),
            submission: String::new(),
            at: clock::millis(),
            state: state.into(),
            why: None,
            product_url: None,
            edit_url: None,
        }
    }
}

impl Sender {
    /// What Themely has of this package.
    pub(super) async fn standing(
        &self,
        token: &Secret,
        id: &str,
        version: &str,
    ) -> Result<Value, Not> {
        let told = self.standing_if_own(token, id, version).await?;
        told.map_err(|(status, answer)| self.why_not(status, &answer, id))
    }

    /// The same, or what Themely said when it doesn't tell this account of this package. That says nothing of any other.
    async fn standing_if_own(
        &self,
        token: &Secret,
        id: &str,
        version: &str,
    ) -> Result<Result<Value, (u16, Value)>, Not> {
        let path = format!("{PACKAGES}/{id}?version={version}");
        let said = ask::any(&path, asked(token, Pace::Person)).await?;
        let answer = || said.json();
        match said.status {
            200 => Ok(Ok(answer()["package"].take())),
            _ if ask::is_no_token(&said) => Err(self.over(token)),
            403 if answer()["error"]["code"] == "namespace_denied" => Ok(Err((403, answer()))),
            status => Err(self.why_not(status, &answer(), id)),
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

    /// What comes of it can be something else since it was looked at: what the user said yes to was that.
    async fn is_still_so(&self, token: &Secret, draft: &Draft) -> Result<(), Not> {
        let there = self.standing(token, &draft.id, &draft.version).await?;
        // It arrived the last time, and the same bytes count once.
        let is_waiting = there["waiting"]["version"] == draft.version.as_str();
        if draft.is_tried && (is_waiting || has_taken(&there, &draft.version)) {
            return Ok(());
        }
        is_free_to_go(&there, &draft.version)?;
        if Comes::of(&there, &draft.may, draft.checks) == draft.comes {
            return Ok(());
        }
        let mut now = lock(&self.now);
        now.draft.take_if(|own| own.look == draft.look);
        Err(Not::NoLook(CHANGED))
    }

    /// Writes down what everything in it is called, before anybody can have it, and that it is on its way: when nothing is heard of it any
    /// more, that is what is known.
    async fn write_first(&self, draft: &Draft) -> Result<(), Not> {
        let (id, own) = (draft.id.clone(), draft.own.clone());
        let trying = Some(draft.as_sent(UNKNOWN));
        self.with_store(move |store| {
            sent::change(store, |list| {
                let last = list.packages.remove(&id).and_then(|before| before.last);
                list.packages.insert(
                    id,
                    Own {
                        last,
                        trying,
                        ..own
                    },
                );
            })
        })
        .await?;
        let mut now = lock(&self.now);
        if let Some(own) = now.draft.as_mut().filter(|own| own.look == draft.look) {
            own.is_tried = true;
        }
        Ok(())
    }

    /// Themely said no, so it is certain that it has none.
    async fn never_went(&self, draft: &Draft) {
        let gone = self.change(&draft.id, |own| own.trying = None);
        if gone.await.is_err() {
            log::say("that Themely didn't take a package can't be written down");
        }
        let mut now = lock(&self.now);
        if let Some(own) = now.draft.as_mut().filter(|own| own.look == draft.look) {
            own.is_tried = false;
        }
    }

    async fn change(
        &self,
        id: &str,
        change: impl FnOnce(&mut Own) + Send + 'static,
    ) -> Result<(), Not> {
        let id = id.to_string();
        self.with_store(move |store| {
            sent::change(store, |list| {
                if let Some(own) = list.packages.get_mut(&id) {
                    change(own);
                }
            })
        })
        .await
    }

    /// Asks how this package stands, when that isn't known for good.
    async fn look_at_one(&self, id: &str, own: Own, token: &Secret) -> Result<(), Not> {
        let last = match own.trying {
            Some(trying) if trying.state == NEVER => return Ok(()),
            Some(trying) => match self.settled(id, trying, token).await? {
                Some(last) => Some(last),
                None => return Ok(()),
            },
            None => own.last,
        };
        // What becomes of one that is live is in the catalog.
        let is_over = |last: &Last| matches!(last.state.as_str(), "refused" | "pulled" | "live");
        match last.filter(|last| !is_over(last)) {
            Some(last) => self.look_again(id.to_string(), last, token).await,
            None => Ok(()),
        }
    }

    /// Finds out whether one arrived that nobody heard of again, and keeps that. None: it didn't, or that isn't known yet.
    async fn settled(&self, id: &str, trying: Last, token: &Secret) -> Result<Option<Last>, Not> {
        // It was sent by another account, and only that one can ask.
        let there = self.standing_if_own(token, id, &trying.version).await?;
        let Ok(there) = there else {
            return Ok(None);
        };
        let version = trying.version.as_str();
        let waiting = &there["waiting"];
        let mut last = Last {
            state: "checking".into(),
            ..trying.clone()
        };
        if waiting["version"] == version {
            let name = waiting["id"].as_str().filter(|name| is_name(name));
            last.submission = name.unwrap_or_default().into();
        } else if there["signed"]["version"] == version {
            let is_shown = there["productUrl"].is_string();
            last.state = if is_shown { "live" } else { "accepted" }.into();
        } else if has_taken(&there, version) {
            let highest = there["highest"].as_str().unwrap_or("0.0.0");
            // One that was refused is never the highest. Of another that isn't the last one nobody says what became of it.
            if compare(version, highest) != Ordering::Greater {
                return Ok(None);
            }
            last.state = "refused".into();
        } else {
            let is_late = clock::millis().saturating_sub(trying.at) > ARRIVES;
            if is_late {
                self.change_tried(id, trying, |own| {
                    if let Some(own) = &mut own.trying {
                        own.state = NEVER.into();
                    }
                })
                .await?;
            }
            return Ok(None);
        }
        for (name, into) in [
            ("productUrl", &mut last.product_url),
            ("editUrl", &mut last.edit_url),
        ] {
            *into = there[name].as_str().and_then(ask::page);
        }
        let new = last.clone();
        self.change_tried(id, trying, |own| {
            (own.last, own.trying) = (Some(new), None);
        })
        .await?;
        Ok(Some(last))
    }

    /// Changes what is known of this try, unless another one was made meanwhile.
    async fn change_tried(
        &self,
        id: &str,
        tried: Last,
        change: impl FnOnce(&mut Own) + Send + 'static,
    ) -> Result<(), Not> {
        let is_it = move |own: &mut Own| {
            if own.trying.as_ref() == Some(&tried) {
                change(own);
            }
        };
        self.change(id, is_it).await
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
    pub async fn send(&self, look: &str, is_mine: bool) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        let sender = &self.sender;
        let _one = sender.sending.lock().await;
        let token = sender.token()?;
        let draft = lock(&sender.now).draft.clone();
        let draft = draft
            .filter(|own| own.look == look)
            .ok_or(Not::NoLook(GONE))?;
        if draft.stops {
            let say =
                "Themely takes no theme that the checker has a warning for. Mend those first.";
            return Err(Not::Say(say.into()));
        }
        if draft.is_of_others && !is_mine {
            let say = "Say first that you made the pictures and fonts in it, or may share them.";
            return Err(Not::Say(say.into()));
        }
        sender.is_still_so(&token, &draft).await?;
        sender.write_first(&draft).await?;

        let texts = [("changelog", draft.changes.as_str())];
        let file = ("file", draft.bytes.as_slice());
        let said = match ask::file(SUBMISSIONS, &token, file, &texts).await {
            // Something on the way can say this too, so it says nothing of Themely.
            Ok(said) if said.status >= 500 => Err(Not::Away(format!("HTTP {}", said.status))),
            said => said,
        };
        let said = match said {
            Ok(said) => said,
            Err(Not::Away(why)) => {
                log::say(&format!("a package didn't get to Themely: {why}"));
                return Err(Not::Say(LOST.into()));
            }
            Err(why) => {
                sender.never_went(&draft).await;
                return Err(why);
            }
        };
        let mut answer = said.json();
        if said.status != 202 {
            sender.never_went(&draft).await;
            if ask::is_no_token(&said) {
                return Err(sender.over(&token));
            }
            return Err(sender.why_not(said.status, &answer, &draft.id));
        }
        let submission = answer["submission"].take();
        let name = submission["id"].as_str().filter(|name| is_name(name));
        let mut last = draft.as_sent("checking");
        last.submission = name.unwrap_or_default().into();
        learn(&mut last, &submission);
        let told = told_of(&draft.id, &draft.own.title, &last);
        log::say(&format!(
            "{} {} was sent to Themely",
            draft.id, draft.version
        ));
        let kept = sender.change(&draft.id, move |own| {
            (own.last, own.trying) = (Some(last), None);
        });
        if kept.await.is_err() {
            // It was written before that it is on its way, and that is settled later.
            log::say("what was sent to Themely can't be written down");
        }
        Ok(told)
    }

    /// The last version of all that was sent, as `WireSentAll`. `is_now`: Themely is asked, when somebody is signed in. `only`: about that
    /// package alone.
    pub async fn sent(&self, is_now: bool, only: Option<&str>) -> Result<Value, Not> {
        let sender = &self.sender;
        let read = || sender.with_store(|store| store.within(sent::read));
        let mut say = None;
        let token = sender.token().ok();
        if let Some(token) = token.filter(|_| is_now && self.is_on) {
            let mut all = read().await?.packages;
            all.retain(|id, _| only.is_none_or(|only| only == id));
            for (id, own) in all {
                if let Err(why) = sender.look_at_one(&id, own, &token).await {
                    say = Some(why.to_string());
                    break;
                }
            }
        }
        // What everybody can get is live, whoever is signed in, and what was pulled is told to everybody.
        let seen = self.kept().await;
        let list = read().await?;
        let mut all: Vec<Value> = list
            .packages
            .iter()
            .filter_map(|(id, own)| {
                let mut told = told_of(id, &own.title, own.newest()?);
                let listed = seen.as_ref().and_then(|seen| seen.catalog.package(id));
                let version = told["version"].as_str().unwrap_or_default();
                if let Some(pulled) = listed.and_then(|own| own.pulled(version)) {
                    told["why"] = line(&pulled.reason).into();
                    told["state"] = "pulled".into();
                } else if told["state"] != "pulled"
                    && listed
                        .is_some_and(|own| own.versions.iter().any(|one| one.version == version))
                {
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
