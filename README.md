# awb-rs

A cross-platform, semi-automated MediaWiki editor — a modern take on
[AutoWikiBrowser](https://en.wikipedia.org/wiki/Wikipedia:AutoWikiBrowser).
Not a clone: same core idea (build a list, apply rules, review each diff, save),
with a faster review loop and fewer ways to shoot yourself in the foot.

![awb-rs screenshot (sample data)](docs/screenshot.png)

## What's different from AWB

- **Runs everywhere** — Windows, macOS and Linux (Tauri: small native installers, no .NET).
- **Live preview** — edit a rule and the diff of the current page updates instantly, with
  per-rule match counts and inline regex errors as you type.
- **Word-level diffs** with line numbers, byte delta and +/− stats.
- **Protected regions** — comments, `<nowiki>`, `<pre>`, code and math are shielded from rules.
  If a rule would still damage one, the page is refused instead of silently saved.
- **Automatic edit summaries** built from the names of the rules that fired.
- **Keyboard-first** — `Ctrl/⌘+S` save, `Ctrl/⌘+D` skip, `Ctrl/⌘+Enter` start/pause.
- **Paste anything** into the page list: titles, `* [[links|labels]]`, or article URLs.
- **Rule sets are plain JSON** — easy to share, diff and version.
- **Safe by default** — `maxlag` back-off, `assert=user`, edit-conflict detection with automatic
  reload, CSRF token refresh, passwords never stored.
- Light and dark themes.

## Regex rules

Rules use [`fancy-regex`](https://docs.rs/fancy-regex): backreferences (`\1`, `\k<name>`),
lookahead/lookbehind, atomic groups and possessive quantifiers all work.

Replacements follow .NET conventions so rules from AWB keep working:

| Syntax            | Meaning                                       |
| ----------------- | --------------------------------------------- |
| `$1`, `${1}`      | numbered group (`$1a` = group 1 then `a`)     |
| `${name}`         | named group                                   |
| `$&`, `$0`        | whole match                                   |
| `$$`              | literal `$`                                   |

Per-rule flags: regex/plain text, case sensitivity, multiline (`^`/`$` per line), dot-matches-newline,
and a maximum number of replacements per page.

## Project layout

```
crates/awb-core/   Rust library — no UI dependencies
  src/api.rs         MediaWiki Action API client (login, read, edit, page lists)
  src/rules.rs       rule engine (fancy-regex)
  src/protect.rs     masking of comments / nowiki / code / math
  src/process.rs     per-page pipeline: protect → rules → restore → skip checks → diff
  src/diff.rs        line diff with word-level emphasis
  src/pagelist.rs    list sources and title cleanup
src-tauri/         Tauri 2 desktop shell (thin async commands over awb-core)
ui/                Svelte 5 + TypeScript frontend (built with Vite)
```

The core crate is deliberately UI-agnostic so it can later back a CLI or headless bot mode.

## Development

Prerequisites: Rust (stable), Node.js 22+, and the
[Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your OS
(on Debian/Ubuntu: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libayatana-appindicator3-dev`).

```bash
npm install
npm run tauri dev       # run the app with hot reload
npm run tauri build     # build installers for the current OS
```

Other useful commands:

```bash
cargo test -p awb-core                                   # core unit tests
npm run check                                            # type-check the frontend
cargo run -p awb-core --example smoke -- en.wikipedia.org "Main Page"   # read-only live API check
```

## Logging in

awb-rs uses [bot passwords](https://www.mediawiki.org/wiki/Manual:Bot_passwords): create one at
`Special:BotPasswords` with the *Edit existing pages* grant, then log in as `YourName@BotName`.
OAuth support is planned.

Like AutoWikiBrowser, awb-rs respects each wiki's approval list. At login it reads
`Project:AutoWikiBrowser/CheckPageJSON` and `Project:AutoWikiBrowser/Config` and applies AWB's rules:
wikis without a CheckPage (or with `allusersenabled`) are open to everyone; otherwise the account must be
listed under `enabledusers` or `enabledbots`, or be an administrator. Unapproved accounts are logged out
immediately. Bot mode additionally requires an `enabledbots` listing **and** the MediaWiki `bot` right.

See [TODO.md](TODO.md) for planned features.

## Status

Early scaffold. Working: connect, bot-password login, page lists (category with subcategory depth,
search, what-links-here, transclusions, links on page, prefix, user contributions, paste), rule
editing with live preview, review/skip/save loop, rule set import/export.

Ideas next: OAuth 2, general fixes (typos list, citation cleanup), per-wiki settings profiles,
side-by-side diff, rendered preview, saving list progress across sessions, and a CLI.
