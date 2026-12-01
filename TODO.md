# TODO

Planned features — **not started**. Each is implemented only when explicitly green-lit.

## Rules

- [ ] **Local rule library** — named rule sets stored as JSON files in the app data folder
      (e.g. `~/.config/awb-rs/rulesets/`); sidebar to switch, rename, duplicate, tag and delete
      sets. Plain files so they're easy to back up, sync and share.
- [ ] **Rule snippets** — save individual rules to a personal snippet collection and insert or
      drag them into any rule set.
- [ ] **Regex tester panel** — a regexr / regex101-style workbench: sample text with live match
      highlighting, capture-group breakdown, replacement preview and a short explanation of the
      pattern; one click to turn it into a rule.
- [ ] **Import AWB settings** — read AutoWikiBrowser's XML settings files and convert their
      find-and-replace rules (and relevant options) into an awb-rs rule set.
- [ ] **Rule scopes** — restrict a rule to: article body only, outside templates, inside
      templates only, specific sections, specific namespaces.
- [ ] **Conditional rules (simple)** — no-code conditions in the UI:
      `if [dropdown: title / page text / namespace / category / template] [dropdown: contains /
      doesn't contain / matches / equals] [input]` → then apply the rule. Anything more advanced
      is done with Lua (see *Plugin system*).
- [ ] **General fixes as modules** — built-in, individually toggleable fix modules, each a
      separate tested Rust module, covering the fixes already performed by **AjustesPlus**
      (pt.wiki) — e.g. heading spacing, link simplification (`[[A|A]]` → `[[A]]`), duplicate
      category removal, reference punctuation, extra blank lines, Unicode cleanup. Per-wiki
      profiles so each wiki gets its own conventions.

## Review

- [ ] **Side-by-side diff** — an option to show old and new text in two columns instead of the
      current unified (line-by-line) view; remembered as a preference.
- [ ] **Undo the last save** — one click to revert your own most recent edit (via the API's
      `undo` / `undoafter`), with its own edit summary.

## Automation & safety

- [ ] **Bot mode** — unattended saving, available **only** to accounts that are approved under
      `enabledbots` on the wiki's AWB CheckPage **and** hold the MediaWiki `bot` right (already
      exposed by the core as `Access::bot_mode`). Configurable throttle (edits/minute), stop
      after N edits, prominent Stop button, respects `{{bots}}` / `{{nobots}}`.
- [ ] **Emergency-stop check** — while running, poll the user's talk page (and optionally a
      configured stop page); pause immediately when it changes, as bot policies require.
- [ ] **Dry-run mode** — run the whole list without saving anything and produce a report
      (HTML/CSV) of every would-be diff, skip reason and summary.

## Interface

- [ ] **Command palette (Ctrl/⌘+K)** — fuzzy-searchable list of every action (start, skip,
      save, switch rule set, toggle options, jump to page…) with their shortcuts.
- [ ] **Auto-update** — Tauri updater plugin with signed releases; check on startup, show
      release notes, install on confirm.

## Extensibility

- [ ] **Plugin system with Lua** — sandboxed Lua scripts (e.g. via `mlua`) that can transform
      page text, define advanced conditions for rules, add list sources and react to events
      (page loaded, before save). Explicit permissions; no file or network access by default.

## Done

- [x] Check AutoWikiBrowser approval at login (`Project:AutoWikiBrowser/CheckPageJSON` and
      `Project:AutoWikiBrowser/Config`, same rules as AWB).
