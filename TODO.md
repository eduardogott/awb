# TODO

Everything planned so far is done (see [CHANGELOG.md](CHANGELOG.md)). New ideas go below, and are
implemented only when explicitly green-lit.

## Ideas

- [ ] Read the rest of the wiki's AWB Config page (`messages`, `nogenfixes`, `noregextypofix`,
      `underscoretitles`) and honour it.
- [ ] Typo list (RegExTypoFix) from the wiki's `typolink`, as a built-in rule set.
- [ ] More list sources: watchlist, recent changes, new pages, database dumps, PetScan.
- [ ] List operations: union, difference, intersection, filters by namespace or title regex.
- [ ] Rendered preview of the page after the edit.
- [ ] Accept or reject individual diff hunks before saving.
- [ ] OAuth 2 login.
- [ ] Per-wiki profiles (URL, account, summary, rule set and fixes in one click).
- [ ] Command-line tool on top of `awb-core` for headless runs.
- [ ] Publish the wiki page from CI (like AjustesPlus and Atalaia).

## Done in 0.2.0

- [x] Local rule library (rule sets as files, tags, duplicate, delete) and rule snippets.
- [x] Regex workbench (regex101-style: highlighting, groups, replacement, explanation).
- [x] Import AWB settings (find-and-replace rules, skip options, summary, saved list).
- [x] Rule scopes (outside/inside templates, sections, namespaces).
- [x] Simple conditions (title/text/namespace/category/template), with Lua for advanced ones.
- [x] General fixes as modules, ported from AjustesPlus, per wiki.
- [x] Side-by-side diff.
- [x] Undo the last save.
- [x] Bot mode (approved bot accounts only), with throttle and edit limit.
- [x] Emergency stop (talk-page messages and an optional stop page).
- [x] Dry run with HTML/CSV report.
- [x] Command palette (Ctrl/⌘+K).
- [x] Auto-update (signed releases).
- [x] Lua plugin system (sandboxed `skip` and `transform`).
- [x] Skip "in use" pages and `{{bots}}`/`{{nobots}}` exclusions by default.
- [x] Save the bot password in the system keychain.
- [x] Remember the page list across restarts.

## Done in 0.1.0

- [x] Check AutoWikiBrowser approval at login (`Project:AutoWikiBrowser/CheckPageJSON` and
      `Project:AutoWikiBrowser/Config`, same rules as AWB).
