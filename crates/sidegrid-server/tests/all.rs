//! All tests of this crate that see it from outside, as one program: each file as one of its own was linked again, and ran alone.
//! A new file is named here, or it isn't run (tools/check.mjs says so).
mod accounts;
mod agents;
mod codex_limits;
mod connections;
mod deck;
mod discord;
mod displays;
mod editors;
mod first_start;
mod fonts;
mod games;
mod infopanel;
mod kept;
mod library;
mod market;
mod moves;
mod outside;
mod packages;
mod panel;
mod parts;
mod pieces;
mod plugin_device;
mod plugin_format;
mod plugin_keys;
mod plugin_live;
#[path = "support/plugin_stand_ins.rs"]
mod plugin_stand_ins;
mod plugins;
mod programs;
mod remote_values;
mod remotes;
mod report;
mod rust_panel;
mod scenes;
mod secure;
mod sending;
mod server;
#[path = "support/accounts.rs"]
mod services;
mod shown_by;
mod signed_in;
mod spotify;
#[path = "support/stand_ins.rs"]
mod stand_ins;
mod streamerbot;
#[path = "support/studio.rs"]
mod studio;
mod support;
#[path = "support/themely.rs"]
mod themely;
mod themes;
mod trying;

/// Not a test: the server itself, in a process that asks the stand-in instead of the internet, and believes the made-up root key when it is
/// given one. The tests start it.
#[test]
fn the_server_with_a_stand_in() {
    let Ok(at) = std::env::var(studio::STAND_IN) else {
        return;
    };
    sidegrid_sources::stand_in(at.parse().expect("an address"));
    if let Ok(root) = std::env::var(themely::ROOT) {
        sidegrid_formats::signed::stand_in(&root);
    }
    let _ = sidegrid_server::serve::run(None);
}
