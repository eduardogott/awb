# awb-rs

Version **0.2.0** — see the [changelog](CHANGELOG.md) (in Portuguese). **Status:** beta.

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
- **Rule library and snippets** — rule sets are JSON files with tags; reusable single rules.
- **Regex workbench** — regex101-style: live highlighting, groups, replacement result and a
  token-by-token explanation.
- **Scopes and conditions** — a rule can apply only outside/inside templates, in chosen sections or
  namespaces, and only when the title/text/category/template matches (or a Lua expression holds).
- **General fixes**, ported from AjustesPlus (links, headings, refs, categories, image options,
  tracking parameters, `urlmorta`, `{{Múltiplos problemas}}`…), per wiki — they ride along with your
  rules but never make a cosmetic-only edit by default.
- **Lua plugins** — sandboxed `skip`/`transform` hooks with regex helpers.
- **Dry run** with an HTML/CSV report, **bot mode** for approved bot accounts (throttle, edit limit,
  stop button) and an **emergency stop** on talk-page messages or a stop page.
- **Import AWB settings** (`.xml`), **undo last save**, **side-by-side diff**, **command palette**
  (Ctrl/⌘+K), **auto-update**, saved logins in the system keychain and a list that survives restarts.
- Skips pages "in use" and pages that exclude bots (`{{nobots}}`, `{{bots|deny=…}}`) by default.
- **English and Portuguese interface**, switchable in Settings (follows the system language by default); light and dark themes.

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

Interface strings live in `ui/src/lib/i18n/` (`en.ts`, `pt.ts`). The type checker fails if a
translation is missing a key, so adding a language means adding one file and registering it in
`index.svelte.ts`.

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

## Versioning

awb-rs uses [semantic versioning](https://semver.org/), like AjustesPlus and Atalaia:
`0.MINOR.PATCH` until 1.0 — a new feature bumps MINOR, a fix bumps PATCH. The current version is
shown next to the name in the app's top bar, and every release is described in
[CHANGELOG.md](CHANGELOG.md) (in Portuguese, like the wiki page).

The version lives in `Cargo.toml` (`[workspace.package]`, shared by both crates), `package.json`
(Tauri reads it from there), the line under the title of this README and the infobox of
`wiki/awb-rs.wiki`. Never edit them by hand:

```bash
npm run version:bump -- 0.2.0   # updates every place and adds a CHANGELOG entry to fill in
npm run version:check           # verifies they all agree (also runs in CI)
```

To release:

1. Bump the version and fill in the new `CHANGELOG.md` entry; add a line for it under
   *Histórico de versões* in `wiki/awb-rs.wiki`.
2. Commit, then tag: `git tag v0.2.0 && git push --tags`.
3. The *Release* workflow builds the Windows, macOS and Linux installers into a **draft** GitHub
   release. Review it and publish.

   **Auto-update** needs the release to be signed: add the repository secrets
   `TAURI_SIGNING_PRIVATE_KEY` (the private key file's contents) and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. The matching public key is in `src-tauri/tauri.conf.json`.
   Without the secrets, releases still build — just without update files.
4. The wiki page ([Usuário:Hyperxzy/awb-rs](https://pt.wikipedia.org/wiki/Usu%C3%A1rio:Hyperxzy/awb-rs))
   is published from `wiki/awb-rs.wiki` by the *Wiki* workflow, like AjustesPlus and Atalaia.

### Publishing the wiki page

The *Wiki* workflow publishes `wiki/awb-rs.wiki` with a bot password (`npm run wiki:publish`):

- on every push to `main` that changes the page, when the repository variable
  `PUBLICAR_NA_WIKI` is `sim`; or by hand with *Run workflow* › *Publicar na wiki* (with *Só simular*
  to preview).
- It needs the secrets `WIKI_BOT_USER` (e.g. `Hyperxzy@awb-rs`) and `WIKI_BOT_PASSWORD`, from a bot
  password with *Edit existing pages* and *Create, edit, and move pages*. It runs in the `wiki`
  environment, which can require approval (Settings › Environments › wiki).
- If someone edited the page on the wiki, it is not overwritten: bring the change into
  `wiki/awb-rs.wiki`, or run the workflow with *Substituir a página mesmo se editada na wiki*.

## Logging in

awb-rs uses [bot passwords](https://www.mediawiki.org/wiki/Manual:Bot_passwords): create one at
`Special:BotPasswords` with the *Edit existing pages* grant, then log in as `YourName@BotName`.
OAuth support is planned.

Like AutoWikiBrowser, awb-rs respects each wiki's approval list. At login it reads
`Project:AutoWikiBrowser/CheckPageJSON` and `Project:AutoWikiBrowser/Config` and applies AWB's rules:
wikis without a CheckPage (or with `allusersenabled`) are open to everyone; otherwise the account must be
listed under `enabledusers` or `enabledbots`, or be an administrator. Unapproved accounts are logged out
immediately and pointed to the wiki's request page (not the CheckPage, which only lists approved
accounts): [Wikipédia:Semirrobôs/pedidos](https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:Semirrob%C3%B4s/pedidos)
on pt.wikipedia, [Wikipedia:Requests for permissions/AutoWikiBrowser](https://en.wikipedia.org/wiki/Wikipedia:Requests_for_permissions/AutoWikiBrowser)
on en.wikipedia (more can be added in `crates/awb-core/src/access.rs`). Bot mode additionally requires an `enabledbots` listing **and** the MediaWiki `bot` right.
On pt.wikipedia these are [Wikipédia:AutoWikiBrowser/CheckPageJSON](https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:AutoWikiBrowser/CheckPageJSON)
and [Wikipédia:AutoWikiBrowser/Config](https://pt.wikipedia.org/wiki/Wikip%C3%A9dia:AutoWikiBrowser/Config).

See [TODO.md](TODO.md) for planned features.

## Status

Beta. See [CHANGELOG.md](CHANGELOG.md) for what each version added and [TODO.md](TODO.md) for ideas.
