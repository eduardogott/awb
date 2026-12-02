//! Core engine for awb-rs, a cross-platform semi-automated MediaWiki editor.
//!
//! This crate has no UI dependencies. The Tauri app drives it, and it can
//! equally back a CLI or a headless bot.
//!
//! * [`access`]: AutoWikiBrowser CheckPage approval rules
//! * [`api`]: async MediaWiki Action API client (login, read, edit, lists)
//! * [`rules`]: find-and-replace rules using `fancy-regex`
//! * [`protect`]: keep rules away from comments, `<nowiki>`, code, math
//! * [`process`]: the per-page pipeline producing new text and a diff
//! * [`exclusion`]: "in use" banners and `{{bots}}`/`{{nobots}}`
//! * [`credentials`]: bot passwords in the OS keychain
//! * [`diff`]: line diffs with word-level emphasis
//! * [`pagelist`]: page list sources and title cleanup

pub mod access;
pub mod api;
pub mod credentials;
pub mod diff;
mod error;
pub mod exclusion;
pub mod pagelist;
pub mod process;
pub mod protect;
pub mod rules;

pub use error::{Error, ErrorPayload, Result};
