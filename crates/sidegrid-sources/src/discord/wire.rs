//! What goes over Discord's pipe: a number that says what it is, how long it is, and that much JSON.
use serde_json::Value;

pub const HANDSHAKE: u32 = 0;
pub const FRAME: u32 = 1;
pub const CLOSE: u32 = 2;
pub const PING: u32 = 3;
pub const PONG: u32 = 4;

/// Nothing of Discord's is as long. Whatever says so isn't Discord, or has lost its place.
pub const LARGEST: usize = 1024 * 1024;
const HEAD: usize = 8;

/// What came is nothing Discord says.
#[derive(Debug, PartialEq, Eq)]
pub struct Broken;

pub fn frame(what: u32, body: &[u8]) -> Vec<u8> {
    let length = body.len() as u32;
    let head = [what.to_le_bytes(), length.to_le_bytes()].concat();
    [&head, body].concat()
}

pub fn said(what: u32, value: &Value) -> Vec<u8> {
    frame(what, value.to_string().as_bytes())
}

/// Takes the first whole one out of what came. None: more has to come.
pub fn take(came: &mut Vec<u8>) -> Result<Option<(u32, Vec<u8>)>, Broken> {
    let number = |at: usize| {
        let four = came.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_le_bytes(four))
    };
    let (Some(what), length) = (number(0), number(4)) else {
        return Ok(None);
    };
    if what > PONG {
        return Err(Broken);
    }
    let Some(length) = length.map(|length| length as usize) else {
        return Ok(None);
    };
    if length > LARGEST {
        return Err(Broken);
    }
    if came.len() < HEAD + length {
        return Ok(None);
    }
    let rest = came.split_off(HEAD + length);
    let whole = std::mem::replace(came, rest);
    Ok(Some((what, whole[HEAD..].to_vec())))
}

#[test]
fn a_frame_is_taken_whole_and_garbage_ends_it() {
    let one = said(FRAME, &serde_json::json!({ "a": 1 }));
    let mut came = Vec::new();
    for byte in &one[..one.len() - 1] {
        came.push(*byte);
        assert_eq!(take(&mut came), Ok(None));
    }
    came.push(one[one.len() - 1]);
    came.extend(frame(PING, b""));
    assert_eq!(take(&mut came), Ok(Some((FRAME, b"{\"a\":1}".to_vec()))));
    assert_eq!(take(&mut came), Ok(Some((PING, Vec::new()))));
    assert!(came.is_empty());
    let too_long = [1_u32.to_le_bytes(), (LARGEST as u32 + 1).to_le_bytes()].concat();
    for wrong in [frame(9, b"{}"), too_long, b"HTTP/1.1".to_vec()] {
        assert_eq!(take(&mut wrong.clone()), Err(Broken));
    }
}
