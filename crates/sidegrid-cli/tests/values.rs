//! `sidegrid check --values` shows what a plugin gives for its saved answers.
use serde_json::Value;
use std::path::Path;
use std::process::{Command, Output};
