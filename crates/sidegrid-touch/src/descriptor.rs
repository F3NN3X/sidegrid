//! What a device says of its reports, before anything is made of it. The library makes a field for each that is counted there, so a few
//! bytes can ask for more of them than there is memory.
use std::collections::HashMap;

/// No touchscreen has more fields in one report, bits in one field or usages for one item.
const MOST: u64 = 1024;
/// Nor more fields or usages in all.
const ALL: u64 = 4096;
/// How deep collections lie in each other, and pushes: each that is made copies what is around it.
const DEEP: usize = 16;

/// What the next field is like.
#[derive(Clone, Copy, Default)]
struct Now {
    report: u8,
    count: u64,
    size: u64,
    usages: u64,
    from: Option<u64>,
    to: Option<u64>,
}

/// Whether it is no larger than that of a touchscreen can be. Whether it makes sense is for the library to say.
pub(crate) fn is_small(mut rest: &[u8]) -> bool {
    let (mut now, mut pushed, mut open) = (Now::default(), Vec::new(), 0);
    let (mut fields, mut usages, mut reports) = (0, 0, HashMap::new());
    while let [head, after @ ..] = rest {
        let long = [0, 1, 2, 4][usize::from(head & 3)];
        let Some((value, after)) = after.split_at_checked(long) else {
            return false;
        };
        rest = after;
        let value = value.iter().rev();
        let value = value.fold(0, |all, byte| (all << 8) | u64::from(*byte));
        let item = head & !3;
        match item {
            // As in the library, only the last byte of it counts.
            0x84 => now.report = value as u8,
            0x74 => now.size = value,
            0x94 => now.count = value,
            0xa4 => pushed.push(now),
            0xb4 => match pushed.pop() {
                Some(before) => now = before,
                None => return false,
            },
            0x08 => now.usages += 1,
            0x18 => now.from = Some(value),
            0x28 => now.to = Some(value),
            // A field that goes in, out or both ways, and where a collection begins and ends.
            0x80 | 0x90 | 0xb0 | 0xa0 | 0xc0 => {
                let range = now.from.zip(now.to);
                let own = now.usages + range.map_or(0, |(from, to)| (to + 1).saturating_sub(from));
                usages += own;
                if own > MOST || usages > ALL {
                    return false;
                }
                (now.usages, now.from, now.to) = (0, None, None);
                match item {
                    0xa0 => open += 1,
                    0xc0 => open = usize::saturating_sub(open, 1),
                    _ => {
                        let report = reports.entry((item, now.report)).or_insert(0);
                        *report += now.count;
                        fields += now.count;
                        if now.size > MOST || *report > MOST || fields > ALL {
                            return false;
                        }
                    }
                }
            }
            // A long one. No device has any, and the library would read it as something else.
            0xfc => return false,
            _ => {}
        }
        if open > DEEP || pushed.len() > DEEP {
            return false;
        }
    }
    true
}
