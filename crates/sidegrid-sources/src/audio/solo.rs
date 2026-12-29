//! Solo: one channel is left sounding and the others of its kind are muted, or everything else. Pressed again, every one is as it was
//! before.
use super::{Channel, Kind};
use std::collections::HashSet;

/// What a solo found, so that it can give it back.
pub struct Memory {
    id: String,
    /// It is about everything, and not only about its own kind.
    everything: bool,
    /// The kinds that it mutes.
    kinds: Vec<Kind>,
    /// The mute of each channel it is about, before the solo.
    was: Vec<(String, bool)>,
    /// Channels of the solo that closed during it: when one is back it is silenced again.
    gone: HashSet<String>,
}

/// The newest last. No two are about the same channel.
pub type Memories = Vec<Memory>;

/// The mutes to set (channel id, muted) when `id` is pressed. Pressed again, everything is given back as it was, whether or not
/// it differs from what the channels are now (what they are now may not be what Windows will say in a moment).
/// `everything`: apps and microphones are muted, whatever the channel is. An output never is, or nothing at all would be heard.
pub fn press(
    channels: &[Channel],
    id: &str,
    everything: bool,
    memories: &mut Memories,
) -> Vec<(String, bool)> {
    if let Some(at) = memories.iter().position(|m| m.id == id) {
        return memories.remove(at).was;
    }
    begin(channels, id, everything, memories)
}

/// The mutes to set for a solo that begins now. The other one of the same channel is given back first, like any that shares some with it.
pub fn begin(
    channels: &[Channel],
    id: &str,
    everything: bool,
    memories: &mut Memories,
) -> Vec<(String, bool)> {
    let Some(me) = channels.iter().find(|c| c.id == id) else {
        return Vec::new();
    };
    let kinds = if everything {
        vec![Kind::App, Kind::Input]
    } else {
        vec![me.kind]
    };
    let is_of_it = |c: &&Channel| kinds.contains(&c.kind) || c.id == id;
    let own: HashSet<&str> = channels
        .iter()
        .filter(is_of_it)
        .map(|c| c.id.as_str())
        .collect();
    let mut target: Vec<(String, bool)> =
        channels.iter().map(|c| (c.id.clone(), c.muted)).collect();
    // Another solo that is about some of the same is given back first.
    let shares = |m: &Memory| m.was.iter().any(|(id, _)| own.contains(id.as_str()));
    let (others, rest) = std::mem::take(memories)
        .into_iter()
        .partition::<Vec<_>, _>(shares);
    *memories = rest;
    for (id, was) in others.iter().flat_map(|other| &other.was) {
        if let Some(one) = target.iter_mut().find(|(other, _)| other == id) {
            one.1 = *was;
        }
    }
    let is_own = |(id, _): &&(String, bool)| own.contains(id.as_str());
    memories.push(Memory {
        id: id.to_string(),
        everything,
        kinds,
        was: target.iter().filter(is_own).cloned().collect(),
        gone: HashSet::new(),
    });
    for (other, muted) in &mut target {
        if own.contains(other.as_str()) {
            *muted = other != id;
        }
    }
    changes(channels, target)
}

/// Whether a solo of this channel is on, and then whether it is one of everything.
pub fn is_on(id: &str, memories: &Memories) -> Option<bool> {
    memories.iter().find(|m| m.id == id).map(|m| m.everything)
}

/// The channel that sounds alone now, by the newest solo there is, and how many others are muted by it.
pub fn alone<'a>(channels: &[Channel], memories: &'a Memories) -> Option<(&'a str, usize)> {
    let memory = memories.last()?;
    let is_silent = |id: &str| channels.iter().any(|c| c.id == id && c.muted);
    let others = memory.was.iter().filter(|(id, _)| *id != memory.id);
    Some((&memory.id, others.filter(|(id, _)| is_silent(id)).count()))
}

/// What a solo that is on does to channels that came after it began: they are muted, and remembered as they were.
pub fn joined(channels: &[Channel], memories: &mut Memories) -> Vec<(String, bool)> {
    let mut mutes = Vec::new();
    for memory in memories.iter_mut() {
        let there = |id: &str| channels.iter().any(|c| c.id == id);
        let left: Vec<String> = memory
            .was
            .iter()
            .map(|(id, _)| id.clone())
            .filter(|id| *id != memory.id && !there(id))
            .collect();
        memory.gone.extend(left);
        // One that closed and is back sounds again: it is silenced. One the user unmuted meanwhile, and never closed, is left.
        for c in channels
            .iter()
            .filter(|c| memory.kinds.contains(&c.kind) && memory.gone.remove(&c.id))
        {
            if !c.muted {
                mutes.push((c.id.clone(), true));
            }
        }
        let new: Vec<&Channel> = channels
            .iter()
            .filter(|c| {
                memory.kinds.contains(&c.kind)
                    && c.id != memory.id
                    && !memory.was.iter().any(|(id, _)| *id == c.id)
            })
            .collect();
        for c in new {
            memory.was.push((c.id.clone(), c.muted));
            if !c.muted {
                mutes.push((c.id.clone(), true));
            }
        }
    }
    mutes
}

/// What differs from how the channels are now.
fn changes(channels: &[Channel], target: Vec<(String, bool)>) -> Vec<(String, bool)> {
    target
        .into_iter()
        .filter(|(id, muted)| channels.iter().any(|c| &c.id == id && c.muted != *muted))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apps(muted: [bool; 3]) -> Vec<Channel> {
        let mut list: Vec<Channel> = ["a", "b", "c"]
            .iter()
            .zip(muted)
            .map(|(id, muted)| Channel {
                id: format!("app:{id}"),
                name: id.to_string(),
                kind: Kind::App,
                level: 50,
                muted,
                in_use: false,
                for_calls: false,
            })
            .collect();
        list.push(Channel {
            id: "output:x".into(),
            name: "x".into(),
            kind: Kind::Output,
            level: 50,
            muted: false,
            in_use: true,
            for_calls: true,
        });
        list
    }

    fn apply(channels: &mut [Channel], changes: Vec<(String, bool)>) {
        for (id, muted) in changes {
            channels.iter_mut().find(|c| c.id == id).unwrap().muted = muted;
        }
    }

    #[test]
    fn a_solo_and_its_end_give_back_what_was() {
        let mut channels = apps([false, true, false]);
        let before = channels.clone();
        let mut memories = Memories::new();
        let changes = press(&channels, "app:b", false, &mut memories);
        apply(&mut channels, changes);
        let muted: Vec<bool> = channels.iter().map(|c| c.muted).collect();
        // The one pressed sounds, the others of its kind do not, and the output is not touched.
        assert_eq!(muted, [true, false, true, false]);
        // Another solo in the middle of it still gives back what was before the first.
        let changes = press(&channels, "app:c", false, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(
            channels.iter().map(|c| c.muted).collect::<Vec<_>>(),
            [true, true, false, false]
        );
        let changes = press(&channels, "app:c", false, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(channels, before);
        assert!(press(&channels, "app:gone", false, &mut memories).is_empty());
    }

    #[test]
    fn a_new_app_is_silenced_and_the_soloed_one_gone_can_still_be_turned_off() {
        let mut channels = apps([false, false, true]);
        let mut memories = Memories::new();
        let changes = press(&channels, "app:a", false, &mut memories);
        apply(&mut channels, changes);
        let mut new = channels[0].clone();
        new.id = "app:new".into();
        new.muted = false;
        channels.push(new);
        let changes = joined(&channels, &mut memories);
        assert_eq!(changes, [("app:new".to_string(), true)]);
        apply(&mut channels, changes);
        // The soloed app quits: its second press still gives back everything, the new app unmuted as it came.
        channels.retain(|c| c.id != "app:a");
        let back = press(&channels, "app:a", false, &mut memories);
        assert!(back.contains(&("app:new".to_string(), false)));
        assert!(back.contains(&("app:c".to_string(), true)));
        assert!(back.contains(&("app:b".to_string(), false)));
    }

    #[test]
    fn an_app_that_closes_during_a_solo_is_silenced_when_it_is_back_and_one_that_stayed_is_left() {
        let mut channels = apps([false, false, false]);
        let mut memories = Memories::new();
        let changes = press(&channels, "app:a", false, &mut memories);
        apply(&mut channels, changes);
        // c closes: nothing to do. b is unmuted by the user, and never closed: left alone.
        let mut b_open = channels.clone();
        b_open.retain(|c| c.id != "app:c");
        b_open.iter_mut().find(|c| c.id == "app:b").unwrap().muted = false;
        assert!(joined(&b_open, &mut memories).is_empty());
        // c comes back sounding: silenced once, and then left to the user.
        let back = apps([false, false, false]);
        assert_eq!(joined(&back, &mut memories), [("app:c".to_string(), true)]);
        assert!(joined(&back, &mut memories).is_empty());
    }

    #[test]
    fn a_solo_of_everything_mutes_apps_and_microphones_and_never_an_output() {
        let mut channels = apps([false, true, false]);
        let mut mic = channels[3].clone();
        (mic.id, mic.kind) = ("input:m".into(), Kind::Input);
        channels.push(mic);
        let before = channels.clone();
        let muted = |channels: &[Channel]| channels.iter().map(|c| c.muted).collect::<Vec<_>>();
        let mut memories = Memories::new();
        // One of the apps alone comes first, and is given back by what comes after it.
        let changes = press(&channels, "app:c", false, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(alone(&channels, &memories), Some(("app:c", 2)));
        let changes = press(&channels, "app:a", true, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(muted(&channels), [false, true, true, false, true]);
        assert_eq!(alone(&channels, &memories), Some(("app:a", 3)));
        let changes = press(&channels, "app:a", false, &mut memories);
        apply(&mut channels, changes);
        assert_eq!((&channels, memories.len()), (&before, 0));
        // Told to be one of everything while its own kind alone is muted for it: the microphone too, and all of it comes back.
        let changes = begin(&channels, "app:a", false, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(is_on("app:a", &memories), Some(false));
        let changes = begin(&channels, "app:a", true, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(muted(&channels), [false, true, true, false, true]);
        let changes = press(&channels, "app:a", true, &mut memories);
        apply(&mut channels, changes);
        assert_eq!((&channels, memories.len()), (&before, 0));
        let changes = press(&channels, "output:x", true, &mut memories);
        apply(&mut channels, changes);
        assert_eq!(muted(&channels), [true, true, true, false, true]);
    }
}
