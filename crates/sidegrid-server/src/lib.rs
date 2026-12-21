//! The server behind every display and the studio: its files, its routes, and how it and the desktop app keep each other running.
pub mod app;
pub mod client;
mod clock;
pub mod connections;
pub mod displays;
pub mod folder;
pub mod history;
pub mod http;
mod listen;
pub mod live;
pub mod log;
pub mod logic;
pub mod pc;
pub mod run_file;
pub mod serve;
pub mod stop;
pub mod store;
pub mod values;
