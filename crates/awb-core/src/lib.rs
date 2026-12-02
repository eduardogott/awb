//! Core engine for awb-rs, a cross-platform semi-automated MediaWiki editor.
//!
//! This crate has no UI dependencies. The Tauri app drives it, and it can
//! equally back a CLI or a headless bot.
//!
//! * [`access`]: AutoWikiBrowser CheckPage approval rules
//! * [`awb_import`]: import AutoWikiBrowser settings files
//! * [`api`]: async MediaWiki Action API client (login, read, edit, lists)
//! * [`rules`]: find-and-replace rules using `fancy-regex`
//! * [`protect`]: keep rules away from comments, `<nowiki>`, code, math
//! * [`process`]: the per-page pipeline producing new text and a diff
//! * [`genfixes`]: general fixes (ported from AjustesPlus)
//! * [`exclusion`]: "in use" banners and `{{bots}}`/`{{nobots}}`
//! * [`credentials`]: bot passwords in the OS keychain
//! * [`diff`]: line diffs with word-level emphasis
//! * [`lua`]: sandboxed Lua plugins and conditions
//! * [`tester`]: regex workbench (matches, groups, replacement)
//! * [`scope`]: templates and sections in wikitext
//! * [`pagelist`]: page list sources and title cleanup

pub mod access;
pub mod api;
pub mod awb_import;
pub mod credentials;
pub mod diff;
mod error;
pub mod exclusion;
pub mod genfixes;
pub mod lua;
pub mod pagelist;
pub mod process;
pub mod protect;
pub mod rules;
pub mod scope;
pub mod tester;

pub use error::{Error, ErrorPayload, Result};
