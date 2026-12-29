//! `/api/packages`: what is installed, for the studio. Installing takes two steps: the first gives what the user has to know, and the
//! second is their yes.
use super::answer::{Answer, Wrong, json};
use super::{Shared, asked, said};
use crate::market;
use crate::packages::{Not, Packages};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{StatusCode, Uri};
use axum::response::IntoResponse;
use sidegrid_formats::Rule;
use sidegrid_formats::types::{WireInstall, WirePackageFolder};
use std::sync::Arc;

type App = State<Arc<Shared>>;

impl From<Not> for Wrong {
    fn from(why: Not) -> Self {
        let no = |status, code, say: &str| Self::new(status, code, say);
        match why {
            Not::Files(why) => why.into(),
            Not::Held(say) => no(StatusCode::SERVICE_UNAVAILABLE, "busy", &say),
            Not::Missing => {
                let say = "Package no longer available. Select it again.";
                no(StatusCode::NOT_FOUND, "missing", say)
            }
            Not::Ask => {
                let say = "Review and accept package permissions first.";
                no(StatusCode::PRECONDITION_REQUIRED, "ask", say)
            }
            Not::Package(findings, more) => {
                let say = "Invalid package. Choose a valid .sidegrid file. Nothing installed.";
                no(StatusCode::UNPROCESSABLE_ENTITY, "package", say)
                    .with(findings)
                    .and_more(more)
            }
            Not::Loose(kind, findings, more) => {
                let is_alone = findings.iter().all(|f| f.rule == Rule::Complete);
                let why = match is_alone {
                    true => "Files that belong to it aren't with it",
                    false => "Something in it is wrong",
                };
                let say = format!(
                    "This is the {kind}.json of a {kind}, by itself. {why}, so nothing was installed. Open the .sidegrid file of this {kind} instead. If you have its whole folder, put that in mine\\{kind}s in Sidegrid's data folder."
                );
                no(StatusCode::UNPROCESSABLE_ENTITY, "package", &say)
                    .with(findings)
                    .and_more(more)
            }
            Not::Export(findings, more) => {
                let say = "The package can't be made. Fix the reported errors and try again.";
                no(StatusCode::UNPROCESSABLE_ENTITY, "export", say)
                    .with(findings)
                    .and_more(more)
            }
            Not::Refused(findings, more) => {
                let say = "Themely didn't take it, because something in it is wrong. Nothing was published.";
                no(StatusCode::UNPROCESSABLE_ENTITY, "refused", say)
                    .with(findings)
                    .and_more(more)
            }
            Not::Unsigned { .. } => market::Not::Unsigned { is_known: true }.into(),
            Not::Say(say) => no(StatusCode::UNPROCESSABLE_ENTITY, "package", &say),
        }
    }
}

/// Runs something that reads or writes the files where it holds up no other request.
pub(super) async fn files<T: Send + 'static>(
    shared: &Arc<Shared>,
    work: impl FnOnce(&Packages) -> Result<T, Not> + Send + 'static,
) -> Result<T, Wrong> {
    let packages = Arc::clone(&shared.packages);
    let done = tokio::task::spawn_blocking(move || work(&packages)).await;
    done.map_err(|_| Wrong::failed())?.map_err(Wrong::from)
}

pub async fn all(State(shared): App) -> Answer {
    let told = files(&shared, Packages::told).await?;
    Ok(json(StatusCode::OK, &told))
}

/// The body is the package's file itself. One with a plugin has to be signed by Themely.
pub async fn offer(State(shared): App, body: Bytes) -> Answer {
    let told = shared.market.offer_file(&shared.packages, body).await?;
    Ok(json(StatusCode::CREATED, &told))
}

pub async fn offer_folder(State(shared): App, body: Bytes) -> Answer {
    let WirePackageFolder { folder } = said(&body)?;
    let told = files(&shared, move |packages| packages.offer_folder(&folder)).await?;
    Ok(json(StatusCode::CREATED, &told))
}

/// What is installed, as somebody has changed it since: the user is asked about that.
pub async fn offer_changed(State(shared): App, Path(id): Path<String>) -> Answer {
    let told = files(&shared, move |packages| packages.offer_changed(&id)).await?;
    Ok(json(StatusCode::CREATED, &told))
}

/// Puts a list aside that can't be read. No package goes.
pub async fn start_over(State(shared): App) -> Answer {
    files(&shared, Packages::start_over).await?;
    shared.tell().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn install(State(shared): App, Path(name): Path<String>, body: Bytes) -> Answer {
    let WireInstall { yes, delete } = said(&body)?;
    let market = &shared.market;
    market.is_still_good(&shared.packages, &name).await?;
    let done = files(&shared, move |packages| {
        packages.install(&name, yes, delete)
    });
    if let Err(why) = done.await {
        // One that it needs can be in already.
        let _ = shared.tell().await;
        return Err(why);
    }
    shared.market.judge().await;
    shared.tell().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

pub async fn forget(State(shared): App, Path(name): Path<String>) -> Answer {
    files(&shared, move |packages| packages.forget(&name)).await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// With `?data=true` what its plugin kept goes too.
pub async fn remove(State(shared): App, Path(id): Path<String>, uri: Uri) -> Answer {
    let data = asked(&uri, "data").is_some_and(|data| data == "true");
    files(&shared, move |packages| packages.remove(&id, data)).await?;
    shared.tell().await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
