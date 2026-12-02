// Rule library: every rule set is a JSON file in the app data folder
// (rulesets/*.json); snippets are single rules kept in snippets.json.
import { api, errorMessage } from "./api";
import { t } from "./i18n/index.svelte";
import { newRule, persist, session } from "./session.svelte";
import type { Rule, RuleSet } from "./types";

export interface LibraryEntry {
  file: string;
  name: string;
  tags: string[];
  count: number;
}

const DIR = "rulesets";

function fileId(name: string): string {
  const base =
    name
      .normalize("NFC")
      .replace(/[^\p{L}\p{N} _-]+/gu, "-")
      .replace(/\s+/g, " ")
      .trim()
      .slice(0, 40) || "regras";
  return `${base}-${Math.random().toString(36).slice(2, 6)}.json`;
}

function normalizeSet(raw: Partial<RuleSet>): RuleSet {
  return {
    name: raw.name ?? "",
    description: raw.description ?? "",
    tags: raw.tags ?? [],
    rules: (raw.rules ?? []).map((r) => newRule({ ...r, id: r.id || crypto.randomUUID() })),
  };
}

class Library {
  entries = $state<LibraryEntry[]>([]);
  activeFile = $state<string | null>(null);
  snippets = $state<Rule[]>([]);
  /** False outside the app (e.g. browser preview): the library then stays in memory. */
  available = $state(false);
  private ready = false;

  async init() {
    try {
      await this.refresh();
      this.available = true;
    } catch {
      return; // not running inside the app
    }
    let stored: string | null = null;
    try {
      stored = localStorage.getItem("awb-rs:activeRuleset");
    } catch {
      /* none */
    }
    if (!this.entries.length) {
      // First run with a library: keep the rules the user already had.
      const file = fileId(session.ruleset.name);
      await api.storeWrite(`${DIR}/${file}`, JSON.stringify($state.snapshot(session.ruleset), null, 2));
      await this.refresh();
      stored = file;
    }
    const target = this.entries.find((e) => e.file === stored)?.file ?? this.entries[0]?.file;
    if (target) await this.load(target);
    try {
      const raw = await api.storeRead("snippets.json");
      this.snippets = raw ? (JSON.parse(raw) as Rule[]).map((r) => newRule(r)) : [];
    } catch {
      this.snippets = [];
    }
    this.ready = true;
  }

  async refresh() {
    const files = await api.storeList(DIR);
    const entries: LibraryEntry[] = [];
    for (const file of files) {
      try {
        const set = JSON.parse((await api.storeRead(`${DIR}/${file}`)) ?? "{}") as Partial<RuleSet>;
        entries.push({ file, name: set.name || file, tags: set.tags ?? [], count: set.rules?.length ?? 0 });
      } catch {
        /* unreadable file: ignore */
      }
    }
    entries.sort((a, b) => a.name.localeCompare(b.name));
    this.entries = entries;
  }

  private async load(file: string) {
    const raw = await api.storeRead(`${DIR}/${file}`);
    if (!raw) return;
    session.ruleset = normalizeSet(JSON.parse(raw));
    this.activeFile = file;
    persist("activeRuleset", file);
  }

  /** Save the active set (called, debounced, whenever it changes). */
  async saveActive() {
    if (!this.ready || !this.activeFile) return;
    const set = $state.snapshot(session.ruleset);
    try {
      await api.storeWrite(`${DIR}/${this.activeFile}`, JSON.stringify(set, null, 2));
      const e = this.entries.find((x) => x.file === this.activeFile);
      if (e) Object.assign(e, { name: set.name || e.file, tags: set.tags, count: set.rules.length });
    } catch (err) {
      session.notify("error", errorMessage(err));
    }
  }

  async open(file: string) {
    if (file === this.activeFile) return;
    await this.saveActive();
    await this.load(file);
    session.notify("info", t("library.opened", { name: session.ruleset.name }));
  }

  /** Add a set to the library and open it. */
  async add(set: RuleSet) {
    if (!this.available) {
      session.ruleset = normalizeSet(set);
      return;
    }
    await this.saveActive();
    const file = fileId(set.name);
    await api.storeWrite(`${DIR}/${file}`, JSON.stringify(normalizeSet(set), null, 2));
    await this.refresh();
    await this.load(file);
  }

  async create() {
    await this.add({ name: t("library.newSetName"), description: "", tags: [], rules: [newRule()] });
  }

  async duplicate(file: string) {
    const raw = await api.storeRead(`${DIR}/${file}`);
    if (!raw) return;
    const set = normalizeSet(JSON.parse(raw));
    await this.add({ ...set, name: t("rules.copyOf", { name: set.name }) });
  }

  async remove(file: string) {
    await api.storeDelete(`${DIR}/${file}`);
    const wasActive = file === this.activeFile;
    if (wasActive) this.activeFile = null;
    await this.refresh();
    if (wasActive) {
      if (this.entries[0]) await this.load(this.entries[0].file);
      else await this.create();
    }
  }

  async setTags(file: string, tags: string[]) {
    if (file === this.activeFile) {
      session.ruleset.tags = tags;
      return;
    }
    const raw = await api.storeRead(`${DIR}/${file}`);
    if (!raw) return;
    const set = normalizeSet(JSON.parse(raw));
    set.tags = tags;
    await api.storeWrite(`${DIR}/${file}`, JSON.stringify(set, null, 2));
    await this.refresh();
  }

  // ── Snippets ──────────────────────────────────────────────────────────────

  private async saveSnippets() {
    if (!this.available) return;
    try {
      await api.storeWrite("snippets.json", JSON.stringify($state.snapshot(this.snippets), null, 2));
    } catch (err) {
      session.notify("error", errorMessage(err));
    }
  }

  async addSnippet(rule: Rule) {
    this.snippets = [...this.snippets, newRule({ ...$state.snapshot(rule), id: crypto.randomUUID() })];
    await this.saveSnippets();
    session.notify("success", t("snippets.saved", { name: rule.name || rule.find }));
  }

  async removeSnippet(id: string) {
    this.snippets = this.snippets.filter((s) => s.id !== id);
    await this.saveSnippets();
  }

  insertSnippet(rule: Rule) {
    session.ruleset.rules.push(newRule({ ...$state.snapshot(rule), id: crypto.randomUUID() }));
  }
}

export const library = new Library();
