//! What would be sent: what it says of itself, what everything in it is called, and what comes of it. Nothing is sent here.
use super::*;

impl Shop {
    /// What a package of this says of itself to begin with, as `WireSendAbout`.
    pub async fn about_to_send(
        &self,
        packages: &Arc<Packages>,
        thing: Thing,
    ) -> Result<Value, Not> {
        let packages = Arc::clone(packages);
        let told = self.sender.with_store(move |store| {
            let list = store.within(sent::read)?;
            let before = list.of(&thing.word());
            let last = before.and_then(|(id, own)| told_of(id, own));
            let mut told = if thing.kind.is_none() {
                let Ok(own) = packages.to_send(&thing.name) else {
                    return Err(Refused::Missing);
                };
                let text = |key: &str| own[key].as_str().unwrap_or_default();
                let credits = own["credits"].as_array().cloned().unwrap_or_default();
                let name = thing.name.split_once('.').map_or("", |(_, name)| name);
                json!({
                    "short": name, "title": text("title"), "about": text("about"), "license": text("license"),
                    "credits": credits, "version": text("version"), "fixed": true,
                })
            } else {
                let known = store.within(|root| Known::read(&root.join("mine"), "mine"));
                let doc = thing.doc(&known).ok_or(Refused::Missing)?;
                let title = doc["title"].as_str().unwrap_or_default();
                match before {
                    Some((id, own)) => json!({
                        "short": id.split_once('.').map_or("", |(_, name)| name), "title": own.title, "about": own.about,
                        "license": own.license, "credits": own.credits, "fixed": false,
                        "version": own.last.as_ref().map_or("1.0.0".into(), |last| next(&last.version)),
                    }),
                    None => json!({
                        "short": short(title, ""), "title": title, "about": doc["about"].as_str().unwrap_or_default(),
                        "license": "", "credits": [], "version": "1.0.0", "fixed": false,
                    }),
                }
            };
            if let Some((id, _)) = before {
                told["id"] = id.as_str().into();
            }
            if let Some(last) = last {
                told["last"] = last;
            }
            Ok(told)
        });
        told.await
    }

    /// Puts it together, asks Themely what it has of it, and says what would happen, as `WireSendLook`. Nothing is sent.
    pub async fn look_at_send(
        &self,
        packages: &Arc<Packages>,
        (thing, name, mut cover): (Thing, String, Cover),
        pc: String,
    ) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        let sender = &self.sender;
        let token = sender.token()?;
        let who = lock(&sender.now).who.clone().unwrap_or_default();
        let publisher = who.publisher.ok_or(Not::NoSender)?;
        // What was looked at before isn't what the user sees from here on.
        lock(&sender.now).draft = None;
        let id = match thing.kind {
            Some(_) => format!("{publisher}.{}", name.trim()),
            None => thing.name.clone(),
        };
        if !is_package(&id) {
            let say = "The name on Themely is small letters, digits and dashes, such as load-tile, at most 48. A few words are taken.";
            return Err(Not::Say(say.into()));
        }
        if let Some(why) = lacks(&cover).filter(|_| thing.kind.is_some()) {
            return Err(Not::Say(why.into()));
        }
        let (own_packages, own_thing) = (Arc::clone(packages), thing.clone());
        let fixed = move |_: &Store| match own_thing.kind {
            Some(_) => Ok(Value::Null),
            None => own_packages
                .to_send(&own_thing.name)
                .map_err(|_| Refused::Missing),
        };
        let fixed = sender.with_store(fixed).await?;
        if let Some(version) = fixed["version"].as_str() {
            cover.version = version.into();
        }
        let there = sender.standing(&token, &id, &cover.version).await?;
        let is_there = there["exists"].as_bool();
        let is_there = is_there.ok_or_else(|| Not::Say(ODD.into()))?;
        is_free_to_go(&there, &cover.version)?;

        let list = sender.with_store(|store| store.within(sent::read)).await?;
        cover.names = match list.packages.get(&id) {
            Some(own) if own.of == thing.word() => own.names.clone(),
            Some(own) => self.taken_over(&thing, &id, own).await?,
            None if is_there && thing.kind.is_some() => {
                self.names_of(packages, &thing, &id, &cover.title).await?
            }
            None => Names::default(),
        };
        cover.id = Some(id.clone());
        cover.author = match who.name.is_empty() {
            true => publisher,
            false => who.name.chars().take(LONGEST_AUTHOR).collect(),
        };
        let (own_packages, own_thing) = (Arc::clone(packages), thing.clone());
        let own_cover = cover.clone();
        let ready = tokio::task::spawn_blocking(move || match own_thing.kind {
            None => own_packages.ready_installed(&own_thing.name),
            Some(kind) => {
                let wanted = Wanted {
                    page: None,
                    name: own_thing.name,
                    kind,
                    alerts: None,
                    title: Some(own_cover.title.clone()),
                    author: Some(own_cover.author.clone()),
                };
                own_packages.ready(&wanted, own_cover, &pc)
            }
        });
        let ready = ready.await.map_err(|_| Not::Failed)??;
        if ready.bytes.len() > LARGEST_SENT {
            let say = "It is larger than the 8 MB that Themely takes. Use smaller pictures.";
            return Err(Not::Say(say.into()));
        }
        let costs = self.needed(&ready).await?;
        self.keep_names(&thing, &id, &cover, &ready).await?;
        let (draft, told) = looked(&id, ready, &there, costs)?;
        let mut now = lock(&sender.now);
        // Signed out meanwhile, or in as somebody else.
        if now.token.as_ref() != Some(&token) {
            return Err(Not::NoSender);
        }
        now.draft = Some(draft);
        Ok(told)
    }

    /// Another thing was sent by this name. When that is gone, this one is in its place from now on.
    async fn taken_over(&self, thing: &Thing, id: &str, own: &Own) -> Result<Names, Not> {
        let other = own.of.clone();
        let (kind, name) = other.split_once(' ').unwrap_or_default();
        let is_same_kind = thing.kind.is_some_and(|own| own.word() == kind);
        let (own_kind, own_name) = (thing.kind, name.to_string());
        let is_gone = self.sender.with_store(move |store| {
            let known = store.within(|root| Known::read(&root.join("mine"), "mine"));
            let before = Thing {
                kind: own_kind,
                name: own_name,
            };
            Ok(before.doc(&known).is_none())
        });
        if !is_same_kind || !is_gone.await? {
            let title = &own.title;
            return Err(Not::Say(format!(
                "“{title}” was sent as {id} already, and whoever has it would get this in its place. Choose another name."
            )));
        }
        let mut names = own.names.clone();
        let all = match thing.kind {
            Some(Kind::Widgets) => &mut names.widgets,
            _ => &mut names.themes,
        };
        if let Some(there) = all.remove(name) {
            all.insert(thing.name.clone(), there);
        }
        Ok(names)
    }

    /// Reads the names from the version that people have. When nobody can have one, any name will do.
    async fn names_of(
        &self,
        packages: &Arc<Packages>,
        thing: &Thing,
        id: &str,
        title: &str,
    ) -> Result<Names, Not> {
        let seen: Arc<Seen> = self.current().await?;
        let Some(listed) = seen.catalog.package(id) else {
            return Ok(Names::default());
        };
        let Some(version) = listed.latest() else {
            return Ok(Names::default());
        };
        let got = self.got(packages, (&seen, By::Person), (listed, version), None);
        let own = got.await?.pop().ok_or(Not::Missing)?;
        let (packages, thing) = (Arc::clone(packages), thing.clone());
        let title = title.to_string();
        let read = tokio::task::spawn_blocking(move || {
            let (package, _) = packages.unpacked(&own)?;
            let known = Known::read(package.path(), &own.id);
            let has_plugin = package.path().join("plugin").is_dir();
            names_there(&thing, &title, &known, has_plugin)
        });
        read.await.map_err(|_| Not::Failed)?
    }

    /// What it needs has to be on Themely, or nobody could install it. Gives what of that costs something.
    async fn needed(&self, ready: &Ready) -> Result<Vec<String>, Not> {
        let needs = ready.manifest["needs"]["packages"].as_object();
        let needs: Vec<&String> = needs.into_iter().flatten().map(|(id, _)| id).collect();
        if needs.is_empty() {
            return Ok(Vec::new());
        }
        let seen = self.current().await?;
        let mut costs = Vec::new();
        for id in needs {
            let listed = seen.catalog.package(id);
            let Some(listed) = listed.filter(|own| own.latest().is_some()) else {
                return Err(Not::Say(format!(
                    "It needs {id}, which isn't on Themely, so nobody could use it. Take that out of it, or send {id} first."
                )));
            };
            if seen.shelf.get(id).is_none_or(|own| !own.is_free()) {
                costs.push(listed.title.clone());
            }
        }
        Ok(costs)
    }

    /// Writes down what everything in it is called, before anybody can have it.
    async fn keep_names(
        &self,
        thing: &Thing,
        id: &str,
        cover: &Cover,
        ready: &Ready,
    ) -> Result<(), Not> {
        let title = ready.manifest["title"].as_str().unwrap_or_default();
        let (id, own) = (
            id.to_string(),
            Own {
                of: thing.word(),
                title: title.into(),
                about: cover.about.clone(),
                license: cover.license.clone(),
                credits: cover.credits.clone(),
                names: ready.names.clone(),
                last: None,
            },
        );
        self.sender
            .with_store(move |store| {
                sent::change(store, |list| {
                    let last = list.packages.remove(&id).and_then(|before| before.last);
                    list.packages.insert(id, Own { last, ..own });
                })
            })
            .await
    }
}

/// The names in the version that people have, for when nobody here knows them any more. An error: it isn't one of this thing.
fn names_there(thing: &Thing, title: &str, known: &Known, has_plugin: bool) -> Result<Names, Not> {
    let (own, others) = match thing.kind {
        Some(Kind::Widgets) => (&known.widgets, known.themes.len()),
        _ => (&known.themes, known.widgets.len()),
    };
    let is_like_it = own.len() == 1 && others == 0 && known.screens.is_empty() && !has_plugin;
    let (true, Some(name)) = (is_like_it, own.keys().next()) else {
        let say = format!(
            "What is on Themely as {} has other things in it than “{title}”, and whoever has it would lose those. Choose another name.",
            known.id
        );
        return Err(Not::Say(say));
    };
    let names = BTreeMap::from([(thing.name.clone(), name.clone())]);
    Ok(match thing.kind {
        Some(Kind::Widgets) => Names {
            widgets: names,
            ..Names::default()
        },
        _ => Names {
            themes: names,
            ..Names::default()
        },
    })
}

/// What the user has to fill in first.
fn lacks(cover: &Cover) -> Option<&'static str> {
    if cover.title.is_empty() {
        return Some("Give it a title first.");
    }
    if cover.license.is_empty() {
        return Some("Choose a licence first. It says what others may do with it.");
    }
    if !is_version(&cover.version) {
        return Some("A version is three numbers with dots between, such as 1.2.0.");
    }
    None
}

/// What there is to send, and what the user has to know of it.
fn looked(
    id: &str,
    ready: Ready,
    there: &Value,
    costs: Vec<String>,
) -> Result<(Draft, Value), Not> {
    let kinds = |kind: &str| ready.files.iter().any(|file| file.starts_with(kind));
    let is_of_others = ready.files.iter().any(|file| {
        let file = file.to_lowercase();
        OF_SOMEBODY.iter().any(|ending| file.ends_with(ending))
    });
    let only_screens =
        kinds("screens/") && !["plugin/", "widgets/", "themes/"].into_iter().any(kinds);
    if only_screens {
        let say = "Themely doesn't take a package with nothing but screens yet.";
        return Err(Not::Say(say.into()));
    }
    // As Themely has it: whatever isn't in the folder of something else is about the theme.
    let is_of_theme = |file: &str| {
        let elsewhere = ["plugin/", "widgets/", "screens/"];
        kinds("themes/") && !elsewhere.iter().any(|kind| file.starts_with(kind))
    };
    let findings: Vec<&Finding> = ready.report.findings.iter().take(MOST_FINDINGS).collect();
    let mut warnings = ready
        .report
        .findings
        .iter()
        .filter(|f| f.level == Level::Warning);
    let stops = warnings.any(|f| is_of_theme(&f.file));
    let findings: Vec<Value> = findings
        .into_iter()
        .map(|f| json!({ "level": f.level, "at": place(&f.file, &f.at), "problem": f.problem, "fix": f.fix }))
        .collect();
    let (goes, because, more) = outcome(there, &ready.report.access);
    let text = |key: &str| ready.manifest[key].as_str().unwrap_or_default().to_string();
    let draft = Draft {
        look: keys::new().ok_or(Not::Failed)?,
        id: id.into(),
        version: text("version"),
        title: text("title"),
        bytes: Arc::new(ready.bytes),
        is_of_others,
        stops,
    };
    let mut told = json!({
        "look": draft.look, "id": id, "title": draft.title, "version": draft.version, "bytes": draft.bytes.len(),
        "inside": ready.inside, "left": ready.left, "may": sentences(&ready.report.access), "findings": findings,
        "stops": stops, "others": is_of_others, "costs": costs, "goes": goes, "more": sentences(&more),
    });
    if let Some(because) = because {
        told["because"] = because.into();
    }
    if let Some(before) = there["signed"]["version"].as_str() {
        told["before"] = line(before).into();
    }
    Ok((draft, told))
}
