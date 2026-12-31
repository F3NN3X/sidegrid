//! `/api/parts`: every widget, theme, screen and command there is, for the studio. A display is only given what its screen names.
use super::Shared;
use super::answer::{Answer, Wrong, json};
use super::display::data_file;
use crate::store::{Kind, Refused, Store, beside, built_in_files, disk};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use serde_json::{Map, Value, json as value};
use sidegrid_formats::installed::{self, Use};
use sidegrid_formats::screen::part_folder;
use sidegrid_formats::{Known, embedded_sources};
use std::collections::BTreeMap;
use std::sync::Arc;

type App = State<Arc<Shared>>;

pub async fn all(State(shared): App) -> Answer {
    let (units, scripts) = (shared.values.units(), shared.values.may_run());
    let read = shared.files(move |store| {
        let packages = store.within(|root| {
            let packages = Known::installed(root);
            let ids = packages.iter().map(|known| known.id.as_str());
            let versions = installed::folders(root, ids);
            (packages, versions)
        });
        Ok(value!({
            "widgets": parts(store, Kind::Widgets, &packages, |known| &known.widgets)?,
            "pieces": parts(store, Kind::Pieces, &packages, |known| &known.pieces)?,
            "themes": parts(store, Kind::Themes, &packages, |known| &known.themes)?,
            "screens": parts(store, Kind::Screens, &packages, |known| &known.screens)?,
            "commands": commands(&packages.0),
            "units": units,
            "scripts": scripts,
        }))
    });
    Ok(json(StatusCode::OK, &read.await?))
}

/// Those of one kind: Sidegrid's, those of the packages, each with the version of its package, and the user's own.
fn parts(
    store: &Store,
    kind: Kind,
    (packages, versions): &(Vec<Known>, BTreeMap<String, String>),
    of: fn(&Known) -> &BTreeMap<String, Value>,
) -> Result<Vec<Value>, Refused> {
    let file = |(name, version): (String, String)| value!({ "name": name, "version": version });
    let mut all = Vec::new();
    for (id, doc) in of(Known::builtin()) {
        let files = built_in_files(kind, id);
        let files = files.map(|(name, bytes)| file((name.to_string(), disk::version(bytes))));
        all.push(value!({
            "name": format!("sidegrid/{id}"), "version": disk::version(doc.to_string().as_bytes()), "doc": doc,
            "files": files.collect::<Vec<_>>(),
        }));
    }
    for known in packages {
        for (id, doc) in of(known) {
            let name = format!("{}/{id}", known.id);
            let files = store.within(|root| {
                let folder = part_folder(root, &name, kind.word());
                folder.and_then(|folder| beside(root, &folder, kind).ok())
            });
            let files = files.into_iter().flatten();
            all.push(value!({
                "name": name, "version": versions.get(&known.id), "doc": doc,
                "files": files.map(|one| file((one.name, one.version))).collect::<Vec<_>>(),
            }));
        }
    }
    for own in store.whole(kind)? {
        let files: Vec<_> = own.files.into_iter().map(file).collect();
        let mut told = value!({ "name": format!("mine/{}", own.id), "files": files });
        if let Some(version) = own.version {
            told["version"] = version.into();
        }
        if let Some(doc) = own.doc {
            told["doc"] = doc;
        }
        all.push(told);
    }
    Ok(all)
}

/// What can be done, by the names an action has for it.
fn commands(packages: &[Known]) -> Vec<Value> {
    let told = |name: String, of: &str, def: &Value| {
        // How a plugin does it is not for a page.
        let keys = ["title", "about", "with", "confirm", "ask", "tells"];
        let said = keys
            .iter()
            .filter_map(|key| Some((key.to_string(), def.get(*key)?.clone())));
        let mut told = value!({ "name": name, "of": of, "command": Value::Object(said.collect::<Map<_, _>>()) });
        if let Some(connection) = def.get("connection") {
            told["connection"] = connection.clone();
        }
        told
    };
    let mut all = Vec::new();
    for (id, source) in embedded_sources() {
        let commands = source.get("commands").and_then(Value::as_object);
        let commands = commands.into_iter().flatten();
        all.extend(commands.map(|(name, def)| told(name.clone(), id, def)));
    }
    for known in packages {
        let name = |name: &str| format!("pkg.{}.*.{name}", known.id);
        all.extend(
            known
                .commands()
                .map(|(own, def)| told(name(own), &known.id, def)),
        );
    }
    all
}

/// A file beside a screen, whoever shows it: as `files/<name>` there.
pub async fn screen_file(
    State(shared): App,
    Path((package, screen, file)): Path<(String, String, String)>,
    headers: HeaderMap,
) -> Answer {
    let name = format!("{package}/{screen}");
    let root = shared.store.root();
    let can_use = package == "mine" || installed::state(root, &package) == Use::Yes;
    let folder = part_folder(root, &name, "screens");
    let folder = folder.filter(|_| can_use && file.starts_with("files/"));
    data_file(&shared, folder.ok_or_else(Wrong::missing)?, file, headers).await
}
