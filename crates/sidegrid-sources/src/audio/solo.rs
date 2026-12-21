//! Solo: one channel is left sounding and the others of its kind are muted. Pressed again, every one is as it was before.
use super::{Channel, Kind};
use std::collections::{HashMap, HashSet};

/// What a solo found, so that it can give it back.
pub struct Memory {
    id: String,
    /// The mute of each channel of the kind before the solo.
    was: Vec<(String, bool)>,
    /// Channels of the solo that closed during it: when one is back it is silenced again.
    gone: HashSet<String>,
}

/// One kind has one solo at a time.
pub type Memories = HashMap<Kind, Memory>;

/// The mutes to set (channel id, muted) when `id` is pressed. Pressed again, everything is given back as it was, whether or not
/// it differs from what the channels are now (what they are now may not be what Windows will say in a moment).
pub fn press(channels: &[Channel], id: &str, memories: &mut Memories) -> Vec<(String, bool)> {
    let soloed = memories.iter().find(|(_, m)| m.id == id).map(|(k, _)| *k);
    if let Some(memory) = soloed.and_then(|kind| memories.remove(&kind)) {
        return memory.was;
    }
    let Some(me) = channels.iter().find(|c| c.id == id) else {
        return Vec::new();
    };
    let mut target: Vec<(String, bool)> = channels
        .iter()
        .filter(|c| c.kind == me.kind)
        .map(|c| (c.id.clone(), c.muted))
        .collect();
    // Another solo of the kind is given back first.
    if let Some(other) = memories.remove(&me.kind) {
        for (id, was) in &other.was {
            if let Some(one) = target.iter_mut().find(|(other, _)| other == id) {
                one.1 = *was;
            }
        }
    }
    memories.insert(
        me.kind,
        Memory {
            id: id.to_string(),
            was: target.clone(),
            gone: HashSet::new(),
        },
    );
    for (other, muted) in &mut target {
        *muted = other != id;
    }
    changes(channels, target)
}

/// What a solo that is on does to channels that came after it began: they are muted, and remembered as they were.
pub fn joined(channels: &[Channel], memories: &mut Memories) -> Vec<(String, bool)> {
    let mut mutes = Vec::new();
    for (kind, memory) in memories.iter_mut() {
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
            .filter(|c| c.kind == *kind && memory.gone.remove(&c.id))
        {
            if !c.muted {
                mutes.push((c.id.clone(), true));
            }
        }
        let new: Vec<&Channel> = channels
            .iter()
            .filter(|c| {
                c.kind == *kind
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
            })
            .collect();
        list.push(Channel {
            id: "output:x".into(),
            name: "x".into(),
            kind: Kind::Output,
            level: 50,
            muted: false,
            in_use: true,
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
        let changes = press(&channels, "app:b", &mut memories);
        apply(&mut channels, changes);
        let muted: Vec<bool> = channels.iter().map(|c| c.muted).collect();
        // The one pressed sounds, the others of its kind do not, and the output is not touched.
        assert_eq!(muted, [true, false, true, false]);
        // Another solo in the middle of it still gives back what was before the first.
        let changes = press(&channels, "app:c", &mut memories);
        apply(&mut channels, changes);
        assert_eq!(
            channels.iter().map(|c| c.muted).collect::<Vec<_>>(),
            [true, true, false, false]
        );
        let changes = press(&channels, "app:c", &mut memories);
        apply(&mut channels, changes);
        assert_eq!(channels, before);
        assert!(press(&channels, "app:gone", &mut memories).is_empty());
    }

    #[test]
    fn a_new_app_is_silenced_and_the_soloed_one_gone_can_still_be_turned_off() {
        let mut channels = apps([false, false, true]);
        let mut memories = Memories::new();
        let changes = press(&channels, "app:a", &mut memories);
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
        let back = press(&channels, "app:a", &mut memories);
        assert!(back.contains(&("app:new".to_string(), false)));
        assert!(back.contains(&("app:c".to_string(), true)));
        assert!(back.contains(&("app:b".to_string(), false)));
    }

    #[test]
    fn an_app_that_closes_during_a_solo_is_silenced_when_it_is_back_and_one_that_stayed_is_left() {
        let mut channels = apps([false, false, false]);
        let mut memories = Memories::new();
        let changes = press(&channels, "app:a", &mut memories);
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
}
