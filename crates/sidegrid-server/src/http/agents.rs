//! `/api/agents`: switching the coding agents on and off, what the program that they start tells, and `/api/answer`, where somebody
//! answers one on a display. Only a display can, that is paired and may, and to allow something its key has to be held.
use super::answer::{Answer, Wrong, json};
use super::limits::Lasts;
use super::{Shared, asked as asked_for, said};
use crate::agents::{End, NotSwitched, Waiting};
use crate::displays::Caller;
use axum::body::{Body, Bytes};
use axum::extract::{Extension, State};
use axum::http::{StatusCode, Uri, header};
use axum::response::IntoResponse;
use futures_util::stream;
use serde_json::{Value, json as value};
use sidegrid_agent::ask::{Request, Wanted, is_short};
use sidegrid_agent::event::Now;
use sidegrid_agent::signed::print;
use sidegrid_agent::{Agent, Said};
use sidegrid_formats::types::{
    WireAnswerAgent, WireAnswerAgentAnswer, WireSwitchAgentLimits, WireSwitchAgentLimitsAgent,
    WireSwitchAgents,
};
use sidegrid_sources::Host;
use std::convert::Infallible;
use std::sync::Arc;

type App = State<Arc<Shared>>;

/// Put on a request of the program that an agent starts, once it has shown that it is it: what its answer is signed over.
#[derive(Clone)]
pub struct Hook(pub String);

async fn work<T: Send + 'static>(
    shared: Arc<Shared>,
    work: impl FnOnce(&Shared) -> T + Send + 'static,
) -> Result<T, Wrong> {
    let done = tokio::task::spawn_blocking(move || work(&shared)).await;
    done.map_err(|_| Wrong::failed())
}

pub async fn all(State(shared): App, uri: Uri) -> Answer {
    let with_lines = asked_for(&uri, "lines").is_some_and(|is| is == "1");
    let all = work(shared, move |shared| shared.agents.view(with_lines)).await?;
    Ok(json(StatusCode::OK, &all))
}

pub async fn switch(State(shared): App, body: Bytes) -> Answer {
    let asked: WireSwitchAgents = said(&body)?;
    let seen = asked.seen.map(|seen| seen.to_string());
    let turned = work(shared, move |shared| {
        let instead = asked.instead == Some(true);
        shared.agents.turn(asked.on, seen.as_deref(), instead)
    });
    let now = turned.await?.map_err(not_switched)?;
    Ok(json(StatusCode::OK, &now))
}

pub async fn switch_limits(State(shared): App, body: Bytes) -> Answer {
    let asked: WireSwitchAgentLimits = said(&body)?;
    let agent = match asked.agent {
        Some(WireSwitchAgentLimitsAgent::Codex) => Agent::Codex,
        Some(WireSwitchAgentLimitsAgent::Claude) | None => Agent::Claude,
    };
    let turned = work(shared, move |shared| {
        shared
            .agents
            .turn_limits(agent, asked.on, asked.file.as_deref())
    });
    let now = turned.await?.map_err(not_switched)?;
    Ok(json(StatusCode::OK, &now))
}

fn not_switched(why: NotSwitched) -> Wrong {
    match why {
        NotSwitched::Changed => {
            let say = "What would be written is something else by now. Look at it again.";
            Wrong::new(StatusCode::CONFLICT, "changed", say)
        }
        NotSwitched::Why(say) => Wrong::new(StatusCode::CONFLICT, "agents", say),
    }
}

/// So that they are as they are this moment, not as they were when somebody looked at them last.
async fn look_at_settings(shared: &Arc<Shared>) -> Result<(), Wrong> {
    let look = |shared: &Shared| {
        shared.values.read_settings();
        shared.displays.read();
    };
    work(Arc::clone(shared), look).await
}

impl Shared {
    fn is_answering_on(&self) -> bool {
        self.values.setting("safety.agents") == Some(Value::Bool(true))
    }

    /// Whether an agent can be answered on this display now: it is switched on for all, and for this one.
    fn may_answer(&self, display: &str) -> bool {
        let displays = self.displays.all();
        let is_its = |own: &Value| own["id"] == display && own["answer"] == true;
        self.is_answering_on() && displays.iter().any(is_its)
    }

    /// Whether somebody could see a request now: only on a page that says it shows them, so no agent waits for one that doesn't.
    fn has_who_answers(&self) -> bool {
        let displays = self.displays.all();
        let mut ids = displays.iter().filter_map(|display| display["id"].as_str());
        ids.any(|id| self.values.connections.shows_asks(id) && self.may_answer(id))
    }
}

pub async fn told(
    State(shared): App,
    Extension(Hook(nonce)): Extension<Hook>,
    body: Bytes,
) -> Answer {
    let told: Said = said(&body)?;
    shared.agents.hear(&told);
    let is_asked = matches!(&told, Said::Event(event) if event.now == Now::Waiting);
    if is_asked {
        look_at_settings(&shared).await?;
    }
    let is_wanted = is_asked && shared.has_who_answers();
    let wanted = is_wanted.then(|| shared.agents.wanted(&nonce)).flatten();
    Ok(json(StatusCode::OK, &Wanted { wanted }))
}

/// A request until it is over. However that comes, it is written down: also when the program is gone, which ends the answer to it.
struct Open {
    shared: Arc<Shared>,
    waiting: Waiting,
    nonce: String,
    /// Stands for the request as it came.
    print: String,
    end: End,
}

impl Open {
    async fn answer(&mut self) -> Vec<u8> {
        let shared = &self.shared;
        self.end = self.waiting.end(|| shared.has_who_answers()).await;
        let id = &self.waiting.asked.id;
        let told = shared
            .agents
            .answered(&self.nonce, &self.print, id, &self.end);
        told.map_or_else(
            || b"{}".to_vec(),
            |t| serde_json::to_vec(&t).unwrap_or_default(),
        )
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let (shared, asked) = (Arc::clone(&self.shared), Arc::clone(&self.waiting.asked));
        let end = self.end.clone();
        tokio::task::spawn_blocking(move || {
            shared.agents.answers.add(&shared.store, &asked, &end);
        });
    }
}

pub async fn asked(
    State(shared): App,
    Extension(Hook(nonce)): Extension<Hook>,
    body: Bytes,
) -> Answer {
    let request: Request = said(&body)?;
    // The program asked a moment ago whether somebody can answer. A page that went since then is waited for as any other.
    let is_right = is_short(&request.tool, &request.fields) && shared.is_answering_on();
    let waiting = is_right.then(|| shared.values.asks.ask(request)).flatten();
    let Some(waiting) = waiting else {
        return Ok(json(StatusCode::OK, &value!({})));
    };
    let open = Open {
        shared,
        waiting,
        nonce,
        print: print(&body),
        end: End::Gone,
    };
    // It goes on while it is waited for, so that it is known when the agent doesn't.
    let said = stream::unfold(Some(open), |open| async {
        let mut open = open?;
        Some((Ok::<_, Infallible>(open.answer().await), None))
    });
    let kind = [(header::CONTENT_TYPE, "application/json")];
    let mut answer = (kind, Body::from_stream(said)).into_response();
    answer.extensions_mut().insert(Lasts);
    Ok(answer)
}

/// The app can't: what it shows isn't in front of whoever holds a key.
pub async fn answer(
    State(shared): App,
    Extension(caller): Extension<Caller>,
    body: Bytes,
) -> Answer {
    let Caller::Display { id: display, .. } = &caller else {
        let say = "An agent is only answered on a display.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "not-yours", say));
    };
    let given: WireAnswerAgent = said(&body)?;
    look_at_settings(&shared).await?;
    if !shared.may_answer(display) || !shared.displays.still(&caller) {
        let say = "This is switched off, in the settings or for this display.";
        return Err(Wrong::new(StatusCode::FORBIDDEN, "off", say));
    }
    let end = match given.answer {
        WireAnswerAgentAnswer::Allow if given.confirmed != Some(true) => {
            let say = "This has to be held.";
            return Err(Wrong::new(StatusCode::PRECONDITION_REQUIRED, "hold", say));
        }
        WireAnswerAgentAnswer::Allow => End::Allowed(display.clone()),
        WireAnswerAgentAnswer::Deny => End::Denied(display.clone()),
    };
    shared.values.asks.answer(&given.id, end).map_err(|_| {
        let say = "This is over. It was answered, or the agent doesn't wait for it any more.";
        Wrong::new(StatusCode::CONFLICT, "over", say)
    })?;
    Ok(StatusCode::NO_CONTENT.into_response())
}
