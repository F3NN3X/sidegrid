#![forbid(unsafe_code)]
//! What decides, and nothing else: whether a condition holds, which page a display shows, which alerts are open and what the island
//! says. Every machine is given `now` (milliseconds) and what is known of the values, says what changed, and says when it wants to be
//! asked again (`next`), so nobody has to ask it every second. No clock, no files, no tasks: the server's side makes those.
pub mod alerts;
pub mod cause;
pub mod condition;
pub mod island;
pub mod pages;
pub mod past;
pub mod stage;
pub mod text;
pub mod values;

pub use cause::Called;
pub use condition::{holds, names_in, reads_changes};
pub use text::{Named, Text};
pub use values::{Seen, Values};
