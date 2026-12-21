//! What only Windows can give, on threads of their own. This is the one place of the crate where unsafe code is allowed: every
//! block has its reason beside it, and the rest of the crate sees only safe types.
#![allow(unsafe_code)]
pub mod audio;
mod capture;
mod endpoints;
pub mod media;
mod notify;
mod policy;
