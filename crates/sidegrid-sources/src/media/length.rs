//! Whether a track has an end. A live stream has none, and players don't say so in one way: a browser gives a length that is endless, one
//! that no recording has, or how long the stream has gone on so far, which grows as fast as it plays.
use super::Track;

/// Longer than any recording: seven days, in seconds.
const ENDLESS: f64 = 7.0 * 86_400.0;
/// This near to its end somebody listens who hears a stream as it comes, in seconds. What was fetched ahead lies between the two.
const NEAR: f64 = 30.0;
/// A length grows in lumps, of a few seconds of the stream each: so much more than the time that went by is still growing with it.
const LUMP: f64 = 15.0;
/// It has to grow so many times, for so many seconds, and by this share of them. A player that makes a better guess at the length of a
/// file does so for a moment, and not as fast as it plays.
const TIMES: u32 = 3;
const LASTS: f64 = 20.0;
const AS_FAST: f64 = 0.5;

/// What was seen of the length of one track.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Seen {
    key: String,
    /// The length that was said last, and when it became that, in seconds of any clock.
    length: f64,
    at: f64,
    /// Where in it somebody was then.
    place: f64,
    /// Where and when it began to grow, and how often it did.
    from: (f64, f64),
    grew: u32,
    is_live: bool,
}

/// What is known of a track at `now`, by what was seen `before`. Its length is said in full: whether it counts is what comes out.
pub(super) fn look(before: Option<Seen>, track: &Track, now: f64) -> Option<Seen> {
    let length = track.length?;
    let place = track.position.unwrap_or(0.0);
    let new = |is_live| Seen {
        key: track.key.clone(),
        length,
        at: now,
        place,
        from: (length, now),
        grew: 0,
        is_live,
    };
    if !length.is_finite() || length >= ENDLESS {
        return Some(new(true));
    }
    let Some(mut seen) = before.filter(|seen| seen.key == track.key) else {
        return Some(new(false));
    };
    let grown = length - seen.length;
    if grown == 0.0 {
        return Some(seen);
    }
    // Shorter, or longer at a stroke: something else plays now, such as the video after its advert.
    if grown < 0.0 || grown > now - seen.at + LUMP {
        return Some(new(false));
    }
    // Of clips in a row each begins at 0, however near that is to the end of a short one.
    let has_moved = place - seen.place >= (now - seen.at) * AS_FAST;
    let goes_on = track.playing && has_moved && length - place <= NEAR;
    (seen.length, seen.at, seen.place) = (length, now, place);
    // Once it is known, somebody may go back in it.
    if seen.is_live {
        return Some(seen);
    }
    if !goes_on {
        return Some(new(false));
    }
    seen.grew += 1;
    let (by, over) = (length - seen.from.0, now - seen.from.1);
    seen.is_live = seen.grew >= TIMES && over >= LASTS && by >= over * AS_FAST;
    Some(seen)
}

/// How long it is, for one that has an end.
pub(super) fn length_of(seen: Option<&Seen>) -> Option<f64> {
    seen.filter(|seen| !seen.is_live).map(|seen| seen.length)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is said of a track after each `(seconds since the start, length, place)`.
    fn said(all: &[(f64, f64, f64)], playing: bool) -> Option<f64> {
        let mut seen = None;
        for &(now, length, position) in all {
            let track = Track {
                key: "one".into(),
                playing,
                length: Some(length),
                position: Some(position),
                ..Track::default()
            };
            seen = look(seen, &track, now);
        }
        length_of(seen.as_ref())
    }

    /// A stream that has gone on for an hour, heard `behind` its end, and told every `every` seconds.
    fn stream(behind: f64, every: f64, times: u32) -> Vec<(f64, f64, f64)> {
        let at = |i: u32| f64::from(i) * every;
        (0..times)
            .map(|i| (at(i), 3600.0 + at(i), 3600.0 + at(i) - behind))
            .collect()
    }

    #[test]
    fn a_live_stream_has_no_length() {
        for length in [f64::INFINITY, f64::from(1 << 30), ENDLESS] {
            assert_eq!(said(&[(0.0, length, 5.0)], true), None, "{length}");
        }
        assert_eq!(said(&stream(0.0, 1.0, 30), true), None);
        assert_eq!(said(&stream(25.0, 5.0, 8), true), None);
        // Known by now, and somebody goes back in it while it goes on.
        let mut back = stream(3.0, 5.0, 8);
        back.push((40.0, 3640.0, 600.0));
        assert_eq!(said(&back, true), None);
    }

    #[test]
    fn what_has_an_end_keeps_its_length() {
        // Long, and at its very end.
        assert_eq!(
            said(
                &[(0.0, 43_200.0, 0.0), (43_199.0, 43_200.0, 43_199.0)],
                true
            ),
            Some(43_200.0)
        );
        // First a short length, then the real one. And an advert before a video of the same name.
        assert_eq!(
            said(&[(0.0, 5.0, 0.0), (1.0, 212.0, 1.0)], true),
            Some(212.0)
        );
        assert_eq!(
            said(
                &[(0.0, 15.0, 0.0), (15.0, 15.0, 15.0), (15.5, 630.0, 0.0)],
                true
            ),
            Some(630.0)
        );
        // One short advert after the other, each from its beginning.
        let adverts = [
            (0.0, 6.0, 5.0),
            (6.0, 15.0, 0.0),
            (21.0, 20.0, 0.0),
            (41.0, 30.0, 0.0),
        ];
        assert_eq!(said(&adverts, true), Some(30.0));
        let clips = [
            (0.0, 6.0, 0.0),
            (6.0, 15.0, 0.0),
            (21.0, 20.0, 0.0),
            (41.0, 30.0, 0.0),
            (71.0, 40.0, 0.0),
            (151.0, 50.0, 0.0),
        ];
        for until in 1..=clips.len() {
            let length = clips[until - 1].1;
            assert_eq!(said(&clips[..until], true), Some(length));
        }
        // A file whose length is guessed better and better while it begins.
        let guessed = [
            (0.0, 31.0, 1.0),
            (2.0, 32.0, 3.0),
            (12.0, 33.0, 13.0),
            (24.0, 34.0, 25.0),
            (30.0, 34.5, 31.0),
        ];
        assert_eq!(said(&guessed, true), Some(34.5));
        // One that is fetched while it plays: there is much more of it than was heard.
        let fetched: Vec<_> = (0..30).map(f64::from).map(|i| (i, 120.0 + i, i)).collect();
        assert_eq!(said(&fetched, true), Some(149.0));
        // Paused near its end, for a day.
        assert_eq!(
            said(&[(0.0, 300.0, 290.0), (86_400.0, 300.0, 290.0)], false),
            Some(300.0)
        );
    }

    #[test]
    fn the_video_after_a_stream_has_its_length_again() {
        let mut all = stream(3.0, 5.0, 8);
        all.push((60.0, 240.0, 0.0));
        assert_eq!(said(&all, true), Some(240.0));
    }
}
