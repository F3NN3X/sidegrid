//! All tests of this crate that see it from outside, as one program: each file as one of its own was linked again, and ran alone.
//! A new file is named here, or it isn't run (tools/check.mjs says so).
mod common;
mod containers;
mod handles;
mod misuse;
mod reach;
mod shut_in;
