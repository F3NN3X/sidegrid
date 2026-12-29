//! What would be sent: what it says of itself, what everything in it is called, and what comes of it. Nothing is sent here.
use super::*;
use crate::packages::runs_code;

/// What the user wants looked at.
pub struct ToLook {
    pub thing: Thing,
    /// The second half of its name on Themely.
    pub name: String,
    pub cover: Cover,
    /// What is new in it.
    pub changes: String,
    /// The user said that it is the next version of what is there by this name.
    pub is_next: bool,
    /// What of it goes that only the user can say yes to.
    pub chosen: Chosen,
}

impl Shop {
    /// What a package of this says of itself to begin with, as `WireSendAbout`.
    pub async fn about_to_send(
        &self,
        packages: &Arc<Packages>,
        thing: Thing,
        pc: String,
    ) -> Result<Value, Not> {
        let packages = Arc::clone(packages);
        let publisher = lock(&self.sender.now)
            .who
            .as_ref()
            .and_then(|who| who.publisher.clone());
        let publisher = publisher.unwrap_or_default();
        let told = self.sender.with_store(move |store| {
            let list = store.within(sent::read)?;
            // One that was deleted here isn't what is called the same now.
            let before = list.of(&thing.word()).filter(|(_, own)| own.gone.is_none());
            let last = before.and_then(|(id, own)| Some(told_of(id, &own.title, own.last.as_ref()?)));
            let mut told = if thing.kind.is_none() {
                let Ok(own) = packages.to_send(&thing.name) else {
                    return Err(Refused::Missing);
                };
                let text = |key: &str| own[key].as_str().unwrap_or_default();
                let credits = own["credits"].as_array().cloned().unwrap_or_default();
                let name = thing.name.split_once('.').map_or("", |(_, name)| name);
                json!({
                    "short": name, "title": text("title"), "about": text("about"), "license": text("license"),
                    "credits": credits, "version": text("version"), "author": text("author"), "fixed": true,
                })
            } else {
                let known = store.within(|root| Known::read(&root.join("mine"), "mine"));
                let doc = thing.doc(&known).ok_or(Refused::Missing)?;
                // What is only the user's isn't put before them, or they would send it without having typed it.
                let clean = cleaned(store, &pc, thing.kind.unwrap_or(Kind::Widgets), &doc);
                let clean = clean.map_err(|_| {
                    Refused::Failed("what is the user's own can't be read".into())
                })?;
                let text = |key: &str| clean[key].as_str().unwrap_or_default();
                let title = if clean["title"] == doc["title"] { text("title") } else { "" };
                match before {
                    Some((id, own)) => json!({
                        "short": id.split_once('.').map_or("", |(_, name)| name), "title": own.title, "about": own.about,
                        "license": own.license, "credits": own.credits, "author": publisher, "fixed": false,
                        "version": next_of(own),
                    }),
                    None => json!({
                        "short": short(title, ""), "title": title, "about": text("about"),
                        "license": "", "credits": [], "version": "1.0.0", "author": publisher, "fixed": false,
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
        asked: ToLook,
        pc: String,
    ) -> Result<Value, Not> {
        if !self.is_on {
            return Err(self.is_off());
        }
        let ToLook {
            thing,
            name,
            mut cover,
            changes,
            is_next,
            chosen,
        } = asked;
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
        let known = list.packages.get(&id).filter(|_| is_there);
        let is_known = known.is_some_and(|own| own.of == thing.word() && own.gone.is_none());
        if let Some(other) = known.filter(|own| own.of != thing.word()) {
            self.is_free_of(&thing, &id, other).await?;
        }
        if is_there && !is_known && !is_next {
            return Err(Not::IsNext(is_it_next(&id, &there)));
        }
        cover.names = match known {
            Some(own) => names_from(&thing, own),
            None if is_there && thing.kind.is_some() => {
                self.names_of(packages, &thing, &id, &cover.title).await?
            }
            // Nobody has any of it.
            None => Names::default(),
        };
        cover.id = Some(id.clone());
        // What everybody can see of the author on Themely, and never what their account is called.
        cover.author = publisher;
        let (own_packages, own_thing) = (Arc::clone(packages), thing.clone());
        let (own_cover, own_pc) = (cover.clone(), pc.clone());
        let makers: Vec<String> = chosen.values().cloned().collect();
        let ready = tokio::task::spawn_blocking(move || match own_thing.kind {
            None => own_packages.ready_installed(&own_thing.name, &own_pc),
            Some(kind) => {
                let wanted = Wanted {
                    page: None,
                    name: own_thing.name,
                    kind,
                    alerts: (kind == Kind::Screens).then_some(Which::Own),
                    title: Some(own_cover.title.clone()),
                    author: Some(own_cover.author.clone()),
                    chosen: Some(chosen),
                };
                own_packages.ready(&wanted, own_cover, &own_pc)
            }
        });
        let ready = ready.await.map_err(|_| Not::Failed)??;
        if ready.bytes.len() > LARGEST_SENT {
            let say = "It is larger than the 8 MB that Themely takes. Use smaller pictures.";
            return Err(Not::Say(say.into()));
        }
        let costs = self.needed(&ready).await?;
        let (own_packages, own_cover, is_fixed) =
            (Arc::clone(packages), cover.clone(), thing.kind.is_none());
        let new = changes.clone();
        let look = move || {
            let mut all = vec![("What's new", new.as_str())];
            if !is_fixed {
                let Cover {
                    title,
                    about,
                    license,
                    ..
                } = &own_cover;
                all.extend([
                    ("Title", title.as_str()),
                    ("Name on Themely", name.as_str()),
                    ("Description", about),
                    ("Licence", license),
                ]);
                let credits = own_cover.credits.iter();
                all.extend(credits.map(|line| ("Made by others", line.as_str())));
            }
            all.extend(makers.iter().map(|by| ("Who made a picture", by.as_str())));
            own_packages.search(&pc).map(|own| own.texts(&all))
        };
        let typed = tokio::task::spawn_blocking(look);
        let typed = typed.await.map_err(|_| Not::Failed)??;
        let waits = ready.waits;
        let own = Own {
            of: thing.word(),
            title: ready.manifest["title"].as_str().unwrap_or_default().into(),
            about: cover.about.clone(),
            license: cover.license.clone(),
            credits: cover.credits.clone(),
            names: ready.names.clone(),
            ..Own::default()
        };
        let (draft, mut told) = looked(&id, ready, &there, (costs, is_fixed))?;
        if let Some(all) = told["own"].as_array_mut() {
            all.splice(0..0, typed);
        }
        let draft = Draft {
            own,
            changes,
            ..draft
        };
        if !is_fixed {
            let (packages, bytes) = (Arc::clone(packages), Arc::clone(&draft.bytes));
            let opened = tokio::task::spawn_blocking(move || packages.opened(&bytes));
            let opened = opened.await.map_err(|_| Not::Failed)??;
            told["drawn"] = self.show(&id, (&draft.own.title, &draft.version), opened)?;
        }
        let mut now = lock(&sender.now);
        // Signed out meanwhile, or in as somebody else.
        if now.token.as_ref() != Some(&token) {
            return Err(Not::NoSender);
        }
        if waits {
            told["waits"] = true.into();
        } else {
            now.draft = Some(draft);
        }
        Ok(told)
    }

    /// Another thing was sent by this name. An error: that one is still here, so the name is its.
    async fn is_free_of(&self, thing: &Thing, id: &str, other: &Own) -> Result<(), Not> {
        let (kind, name) = other.of.split_once(' ').unwrap_or_default();
        let is_same_kind = thing.kind.is_some_and(|own| own.word() == kind);
        let before = Thing {
            kind: thing.kind,
            name: name.to_string(),
        };
        let is_gone = self.sender.with_store(move |store| {
            let known = store.within(|root| Known::read(&root.join("mine"), "mine"));
            Ok(before.doc(&known).is_none())
        });
        let is_gone = is_gone.await? || other.gone.is_some();
        if is_same_kind && is_gone {
            return Ok(());
        }
        let title = &other.title;
        Err(Not::Say(format!(
            "“{title}” was sent as {id} already, and whoever has it would get this in its place. Choose another name."
        )))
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
}

/// What the next version of it would be.
fn next_of(own: &Own) -> String {
    let first = || "1.0.0".into();
    match (&own.trying, &own.last) {
        // Perhaps it never arrived. When it did, that is said when it is looked at.
        (Some(trying), _) => trying.version.clone(),
        (None, Some(last)) => next(&last.version).unwrap_or_else(|| last.version.clone()),
        (None, None) => first(),
    }
}

/// Whether what is there is an earlier version of this can only be answered by its author.
fn is_it_next(id: &str, there: &Value) -> String {
    let version = there["signed"]["version"].as_str();
    let version = version.map(|own| format!(", as version {}", line(own)));
    format!(
        "{id} is already on Themely{}. Is this its next version? Whoever has it gets this in its place.",
        version.unwrap_or_default()
    )
}

/// What everything is called by what was sent before. When that was another thing, this one has its name from now on.
fn names_from(thing: &Thing, own: &Own) -> Names {
    let mut names = own.names.clone();
    let (_, before) = own.of.split_once(' ').unwrap_or_default();
    let all = match thing.kind {
        Some(Kind::Widgets) => &mut names.widgets,
        Some(Kind::Screens) => &mut names.screens,
        _ => &mut names.themes,
    };
    if before != thing.name
        && let Some(there) = all.remove(before)
    {
        all.insert(thing.name.clone(), there);
    }
    names
}

/// The names in the version that people have, for when nobody here knows them any more. An error: it isn't one of this thing.
fn names_there(thing: &Thing, title: &str, known: &Known, has_plugin: bool) -> Result<Names, Not> {
    let (own, others) = match thing.kind {
        // Its widgets and themes go with it, and get their names by their titles again.
        Some(Kind::Screens) => (&known.screens, 0),
        Some(Kind::Widgets) => (&known.widgets, known.themes.len() + known.screens.len()),
        _ => (&known.themes, known.widgets.len() + known.screens.len()),
    };
    let is_like_it = own.len() == 1 && others == 0 && !has_plugin;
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
        Some(Kind::Screens) => Names {
            screens: names,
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
    (costs, is_as_it_is): (Vec<String>, bool),
) -> Result<(Draft, Value), Not> {
    let kinds = |kind: &str| ready.files.iter().any(|file| file.starts_with(kind));
    let is_of_others = ready.files.iter().any(|file| {
        let file = file.to_lowercase();
        OF_SOMEBODY.iter().any(|ending| file.ends_with(ending))
    });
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
    let checks = CHECKS;
    let comes = Comes::of(there, &ready.report.access, checks);
    let text = |key: &str| ready.manifest[key].as_str().unwrap_or_default().to_string();
    let draft = Draft {
        look: keys::new().ok_or(Not::Failed)?,
        id: id.into(),
        version: text("version"),
        own: Own::default(),
        changes: String::new(),
        may: ready.report.access.clone(),
        checks,
        comes: comes.clone(),
        is_tried: false,
        bytes: Arc::new(ready.bytes),
        is_of_others,
        stops,
    };
    let mut told = json!({
        "look": draft.look, "id": id, "title": text("title"), "version": draft.version, "author": text("author"),
        "bytes": draft.bytes.len(), "inside": ready.inside, "left": ready.left, "own": ready.own,
        "may": sentences(&ready.report.access), "findings": findings, "stops": stops, "others": is_of_others,
        "costs": costs, "goes": comes.goes, "more": sentences(&comes.more),
    });
    for (key, all) in [("choices", ready.choices), ("texts", ready.texts)] {
        if !all.is_empty() {
            told[key] = all.into();
        }
    }
    if runs_code(&ready.report.access) {
        told["code"] = true.into();
    }
    if is_as_it_is {
        told["files"] = json!(ready.files);
    }
    if let Some(because) = comes.because {
        told["because"] = because.into();
    }
    if let Some(before) = comes.before {
        told["before"] = before.into();
    }
    Ok((draft, told))
}
