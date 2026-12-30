//! Sound that isn't there, for the browser tests: it does what it is asked and nothing is heard. Its ids are as Windows has them.
use super::{Act, Channel, Hears, Kind, Levels, Link, Machine, No};
use crate::reading::Stop;
use tokio::sync::watch;

pub struct MadeUp;

fn one(kind: Kind, id: &str, name: &str, in_use: bool) -> Channel {
    Channel {
        id: format!("{}:{id}", kind.word()),
        name: name.into(),
        kind,
        level: 70,
        muted: false,
        in_use,
        for_calls: in_use,
    }
}

fn all() -> Vec<Channel> {
    let output = |n: u8| format!("{{0.0.0.00000000}}.{{6F1A7D52-3C08-4E9B-A1C4-90B2D85E7F0{n}}}");
    let input = "{0.0.1.00000000}.{6F1A7D52-3C08-4E9B-A1C4-90B2D85E7F11}";
    vec![
        one(Kind::Output, &output(1), "Speakers", true),
        one(Kind::Output, &output(2), "Music (Virtual)", false),
        one(Kind::Input, input, "Desk microphone", true),
        one(Kind::App, r"C:\Games\game.exe", "Game", false),
    ]
}

fn does(channels: &mut [Channel], act: &Act) -> Result<(), No> {
    let (Act::Level { id, .. } | Act::Mute { id, .. } | Act::Use { id }) = act;
    let at = channels.iter().position(|c| c.id == *id).ok_or(No::Gone)?;
    match act {
        Act::Level { level, .. } => channels[at].level = *level,
        Act::Mute { muted, .. } => channels[at].muted = *muted,
        Act::Use { .. } => {
            let kind = channels[at].kind;
            for (own, channel) in channels.iter_mut().enumerate() {
                if channel.kind == kind {
                    (channel.in_use, channel.for_calls) = (own == at, own == at);
                }
            }
        }
    }
    Ok(())
}

impl Machine for MadeUp {
    fn open(&self) -> Result<Link, Stop> {
        let (channels, seen) = watch::channel(Some(all()));
        let (levels, heard) = watch::channel(Levels::default());
        Ok(Link {
            channels: seen,
            levels: heard,
            send: Box::new(move |acts, hears: Option<Hears>| {
                let mut went = Vec::new();
                channels.send_modify(|all| {
                    let all = all.as_deref_mut().unwrap_or_default();
                    went.extend(acts.iter().map(|act| does(all, act)));
                });
                if let Some(hears) = hears {
                    let _ = hears.send(went);
                }
            }),
            measure: Box::new(|_| {}),
            hung: Box::new(|| false),
            guard: Box::new(levels),
        })
    }

    fn settings(&self) {}
}
