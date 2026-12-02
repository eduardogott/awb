import { api, errorKind, errorMessage } from "./api";
import { t, tn } from "./i18n/index.svelte";
import type { Access, Diff, Login, Page, PageContext, PageListSource, ProcessOptions, ProcessResult, Rule, RuleSet, SiteInfo, UserInfo } from "./types";

export type ItemStatus = "pending" | "current" | "saved" | "skipped" | "error";

export interface ListItem {
  title: string;
  status: ItemStatus;
  note?: string;
  revisionId?: number;
}

export interface LogEntry {
  time: Date;
  level: "info" | "success" | "warn" | "error";
  text: string;
}

const STORAGE_PREFIX = "awb-rs:";

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

/** Stored values over defaults, merging nested objects so new settings get their defaults. */
function merge<T>(fallback: T, stored: unknown): T {
  if (!isPlainObject(fallback) || !isPlainObject(stored)) return (stored ?? fallback) as T;
  const out: Record<string, unknown> = { ...fallback };
  for (const [k, v] of Object.entries(stored)) {
    out[k] = k in fallback ? merge((fallback as Record<string, unknown>)[k], v) : v;
  }
  return out as T;
}

function load<T>(key: string, fallback: T): T {
  try {
    const raw = localStorage.getItem(STORAGE_PREFIX + key);
    return raw ? merge(fallback, JSON.parse(raw)) : fallback;
  } catch {
    return fallback;
  }
}

function loadString(key: string, fallback: string): string {
  try {
    return localStorage.getItem(STORAGE_PREFIX + key) ?? fallback;
  } catch {
    return fallback;
  }
}

export function persist(key: string, value: unknown) {
  try {
    localStorage.setItem(STORAGE_PREFIX + key, typeof value === "string" ? value : JSON.stringify(value));
  } catch {
    /* storage unavailable: settings just won't persist */
  }
}

export function newRule(partial: Partial<Rule> = {}): Rule {
  return {
    id: crypto.randomUUID(),
    name: "",
    enabled: true,
    find: "",
    replace: "",
    mode: "regex",
    caseSensitive: true,
    multiline: false,
    dotAll: false,
    maxReplacements: 0,
    comment: "",
    ...partial,
  };
}

function defaultRuleset(): RuleSet {
  return {
    name: t("defaults.setName"),
    description: "",
    rules: [
      newRule({ name: t("defaults.fixTeh"), find: String.raw`\b([Tt])eh\b`, replace: "$1he" }),
      newRule({ name: t("defaults.doubleSpaces"), find: String.raw`(?<=\S) {2,}(?=\S)`, replace: " " }),
    ],
  };
}

function defaultOptions(): ProcessOptions {
  return {
    protect: { comments: true, nowiki: true, code: true, math: true },
    skip: {
      ifNoChange: true,
      ifInUse: true,
      inUseTemplates: ["Em uso", "Emuso", "Em edição", "Em construção", "In use", "Inuse", "In creation", "Under construction"],
      respectBots: true,
      ifWhitespaceOnly: false,
      ifContains: null,
      ifNotContains: null,
    },
    diffContext: 3,
  };
}

export interface EditPrefs {
  summary: string;
  appendAutoSummary: boolean;
  minor: boolean;
  markBot: boolean;
  skipRedirects: boolean;
  skipMissing: boolean;
}

const defaultPrefs: EditPrefs = {
  summary: "",
  appendAutoSummary: true,
  minor: true,
  markBot: false,
  skipRedirects: true,
  skipMissing: true,
};

class Session {
  // Connection
  wiki = $state(loadString("wiki", "en.wikipedia.org"));
  site = $state<SiteInfo | null>(null);
  user = $state<UserInfo | null>(null);
  access = $state<Access | null>(null);
  /** Username saved in the system keychain for the connected wiki. */
  savedLogin = $state<string | null>(null);
  connecting = $state(false);

  // Configuration (persisted by App.svelte)
  ruleset = $state<RuleSet>(load("ruleset", defaultRuleset()));
  options = $state<ProcessOptions>(load("options", defaultOptions()));
  prefs = $state<EditPrefs>(load("prefs", defaultPrefs));

  // Work queue
  items = $state<ListItem[]>([]);
  currentIndex = $state(-1);
  running = $state(false);

  // Current page
  page = $state<Page | null>(null);
  result = $state<ProcessResult | null>(null);
  /** Non-null once the user hand-edits the proposed text. */
  editedText = $state<string | null>(null);
  manualDiff = $state<Diff | null>(null);

  busy = $state<null | "connecting" | "building" | "loading" | "saving">(null);
  log = $state<LogEntry[]>([]);
  savedTimes = $state<number[]>([]);
  /** False until restoreList() has run, so an empty list never overwrites the saved one. */
  listRestored = false;

  counts = $derived.by(() => {
    const c = { pending: 0, saved: 0, skipped: 0, error: 0, total: this.items.length };
    for (const i of this.items) {
      if (i.status === "pending" || i.status === "current") c.pending++;
      else c[i.status]++;
    }
    return c;
  });

  /** Edits per minute over the last 10 minutes. */
  editRate = $derived.by(() => {
    const cutoff = Date.now() - 10 * 60_000;
    const recent = this.savedTimes.filter((t) => t > cutoff);
    if (recent.length < 2) return 0;
    const span = (Date.now() - recent[0]!) / 60_000;
    return span > 0 ? recent.length / span : 0;
  });

  currentText = $derived(this.editedText ?? this.result?.newText ?? "");
  displayedDiff = $derived(this.editedText !== null ? this.manualDiff : (this.result?.diff ?? null));

  fullSummary = $derived.by(() => {
    const parts = [this.prefs.summary.trim()];
    if (this.prefs.appendAutoSummary && this.editedText === null && this.result?.autoSummary) {
      parts.push(this.result.autoSummary);
    }
    return parts.filter(Boolean).join("; ");
  });

  canSave = $derived(
    !!this.user && !!this.page && !!this.result && this.busy === null && this.currentText !== this.page.content,
  );

  contextFor(page: Page): PageContext {
    return {
      title: page.title,
      namespace: page.namespace,
      categories: page.categories ?? [],
      templates: page.templates ?? [],
      username: this.user?.name ?? null,
    };
  }

  /** Restore the page list saved by the previous run. */
  async restoreList() {
    try {
      const raw = await api.storeRead("list.json");
      if (!raw) return;
      const saved = JSON.parse(raw) as { wiki?: string; items?: ListItem[] };
      const items = (saved.items ?? []).filter((i) => typeof i?.title === "string");
      if (!items.length || this.items.length) return;
      this.items = items.map((i) => (i.status === "current" ? { ...i, status: "pending" as const } : i));
      this.notify("info", tn("log.restored1", "log.restoredMany", items.length));
    } catch {
      /* no saved list, or not running inside the app */
    } finally {
      this.listRestored = true;
    }
  }

  /** Save the list (called, debounced, whenever it changes). */
  async saveList() {
    if (!this.listRestored) return;
    try {
      await api.storeWrite("list.json", JSON.stringify({ wiki: this.wiki, savedAt: new Date().toISOString(), items: this.items }));
    } catch {
      /* not fatal: the list just won't survive a restart */
    }
  }

  notify(level: LogEntry["level"], text: string) {
    this.log = [...this.log.slice(-199), { time: new Date(), level, text }];
  }

  // ── Connection ────────────────────────────────────────────────────────────

  async connect() {
    this.busy = "connecting";
    try {
      this.site = await api.connect(this.wiki);
      this.user = null;
      persist("wiki", this.wiki);
      this.notify("success", t("log.connected", { site: this.site.siteName }));
      void this.refreshSavedLogin();
    } catch (e) {
      this.site = null;
      this.notify("error", t("log.connectFailed", { error: errorMessage(e) }));
      throw e;
    } finally {
      this.busy = null;
    }
  }

  async refreshSavedLogin() {
    try {
      this.savedLogin = await api.savedLogin();
    } catch {
      this.savedLogin = null; // no keychain on this system
    }
  }

  async login(username: string, password: string, remember = false) {
    if (!this.site) await this.connect();
    this.applyLogin(await api.login(username, password, remember));
    if (remember) await this.refreshSavedLogin();
  }

  async loginSaved() {
    if (!this.site) await this.connect();
    this.applyLogin(await api.loginSaved());
  }

  async forgetLogin() {
    try {
      await api.forgetLogin();
      this.savedLogin = null;
      this.notify("info", t("log.loginForgotten"));
    } catch (e) {
      this.notify("error", errorMessage(e));
    }
  }

  private applyLogin(login: Login) {
    const { user, access } = login;
    this.user = user;
    this.access = access;
    if (!access.botMode) this.prefs.markBot = false;
    this.notify("success", t("log.loggedIn", { user: user.name, access: describeAccess(access) }));
    if (login.rememberError) this.notify("warn", t("log.rememberFailed", { error: login.rememberError }));
  }

  async logout() {
    try {
      await api.logout();
    } finally {
      this.user = null;
      this.access = null;
      this.notify("info", t("log.loggedOut"));
    }
  }

  // ── Page list ─────────────────────────────────────────────────────────────

  async buildList(source: PageListSource, limit: number, mode: "append" | "replace") {
    this.busy = "building";
    try {
      const titles = await api.buildList(source, limit);
      this.addTitles(titles, mode);
      this.notify("info", tn("log.added1", "log.addedMany", titles.length));
    } catch (e) {
      this.notify("error", t("log.listFailed", { error: errorMessage(e) }));
    } finally {
      this.busy = null;
    }
  }

  addTitles(titles: string[], mode: "append" | "replace" = "append") {
    if (mode === "replace") {
      this.stop();
      this.items = [];
      this.currentIndex = -1;
      this.clearPage();
    }
    const existing = new Set(this.items.map((i) => i.title));
    const fresh = titles.filter((t) => !existing.has(t)).map((title) => ({ title, status: "pending" as const }));
    this.items = [...this.items, ...fresh];
  }

  removeItems(predicate: (i: ListItem) => boolean) {
    const current = this.items[this.currentIndex];
    this.items = this.items.filter((i) => i === current || !predicate(i));
    this.currentIndex = current ? this.items.indexOf(current) : -1;
  }

  // ── Review loop ───────────────────────────────────────────────────────────

  start() {
    if (!this.site) {
      this.notify("warn", t("log.connectFirst"));
      return;
    }
    this.running = true;
    if (!this.page) void this.advance();
  }

  stop() {
    this.running = false;
  }

  private clearPage() {
    this.page = null;
    this.result = null;
    this.editedText = null;
    this.manualDiff = null;
  }

  private setStatus(index: number, status: ItemStatus, note?: string, revisionId?: number) {
    const item = this.items[index];
    if (item) this.items[index] = { ...item, status, note, revisionId };
  }

  /** Load the next pending page, auto-skipping pages the rules leave alone. */
  async advance() {
    this.clearPage();
    while (this.running) {
      const next = this.items.findIndex((i, idx) => i.status === "pending" && idx !== this.currentIndex);
      if (next === -1) {
        this.running = false;
        this.currentIndex = -1;
        this.notify("success", t("log.listFinished"));
        return;
      }
      if (await this.open(next)) return;
    }
  }

  /** Open item `index` for review. Returns false if it was auto-skipped. */
  async open(index: number): Promise<boolean> {
    const item = this.items[index];
    if (!item) return false;
    if (this.page && this.currentIndex !== index && this.items[this.currentIndex]?.status === "current") {
      this.setStatus(this.currentIndex, "pending");
    }
    this.clearPage();
    this.currentIndex = index;
    this.setStatus(index, "current");
    this.busy = "loading";
    try {
      const page = await api.loadPage(item.title);
      if (!page.exists && this.prefs.skipMissing) {
        this.setStatus(index, "skipped", t("note.missing"));
        return false;
      }
      if (page.redirect && this.prefs.skipRedirects) {
        this.setStatus(index, "skipped", t("note.redirect"));
        return false;
      }
      const result = await api.preview(page.content, $state.snapshot(this.ruleset), $state.snapshot(this.options), this.contextFor(page));
      if (result.skip && this.running) {
        this.setStatus(index, "skipped", describeSkip(result.skip));
        return false;
      }
      this.page = page;
      this.result = result;
      return true;
    } catch (e) {
      this.setStatus(index, "error", errorMessage(e));
      this.notify("error", t("log.pageError", { title: item.title, error: errorMessage(e) }));
      return !this.running;
    } finally {
      this.busy = null;
    }
  }

  /** Re-run the rules on the loaded page (after rules/options change). */
  async refreshPreview() {
    const page = this.page;
    if (!page || this.editedText !== null) return;
    try {
      const result = await api.preview(page.content, $state.snapshot(this.ruleset), $state.snapshot(this.options), this.contextFor(page));
      if (this.page === page) this.result = result;
    } catch (e) {
      this.notify("error", t("log.previewFailed", { error: errorMessage(e) }));
    }
  }

  async setEditedText(text: string) {
    const page = this.page;
    if (!page) return;
    this.editedText = text;
    const diff = await api.diffTexts(page.content, text, this.options.diffContext);
    if (this.page === page && this.editedText === text) this.manualDiff = diff;
  }

  discardManualEdits() {
    this.editedText = null;
    this.manualDiff = null;
  }

  async save() {
    const page = this.page;
    const index = this.currentIndex;
    if (!page || !this.canSave) return;
    this.busy = "saving";
    try {
      const res = await api.savePage({
        title: page.title,
        text: this.currentText,
        summary: this.fullSummary,
        minor: this.prefs.minor,
        bot: this.prefs.markBot,
        baseTimestamp: page.baseTimestamp,
        startTimestamp: page.startTimestamp,
        noCreate: page.exists,
      });
      this.setStatus(index, "saved", res.noChange ? t("note.noChange") : undefined, res.newRevisionId ?? undefined);
      this.savedTimes = [...this.savedTimes.slice(-99), Date.now()];
      this.notify("success", t("log.saved", { title: page.title }));
    } catch (e) {
      this.busy = null;
      if (errorKind(e) === "editConflict") {
        this.notify("warn", t("log.editConflict", { title: page.title }));
        await this.open(index);
      } else {
        this.notify("error", t("log.pageError", { title: page.title, error: errorMessage(e) }));
        if (errorKind(e) === "notLoggedIn") {
          this.user = null;
          this.access = null;
        }
      }
      return;
    } finally {
      this.busy = null;
    }
    if (this.running) await this.advance();
    else this.clearPage();
  }

  async skip(note = t("note.skippedManually")) {
    if (this.currentIndex < 0) return;
    this.setStatus(this.currentIndex, "skipped", note);
    if (this.running) await this.advance();
    else this.clearPage();
  }
}

export function describeAccess(a: Access): string {
  switch (a.reason) {
    case "noCheckPage":
      return t("access.noCheckPage");
    case "allUsersEnabled":
    case "allUsersUserMode":
      return t("access.allUsers");
    case "administrator":
      return t("access.administrator");
    case "listedAsBot":
      return t("access.bot");
    case "listedAsUser":
      return t("access.user");
    case "notListed":
      return t("access.none");
  }
}

export function describeSkip(s: NonNullable<ProcessResult["skip"]>): string {
  switch (s.kind) {
    case "noChange":
      return t("skip.noChange");
    case "whitespaceOnly":
      return t("skip.whitespaceOnly");
    case "inUse":
      return t("skip.inUse", { template: s.template });
    case "botsDenied":
      return t("skip.botsDenied", { template: s.template });
    case "contains":
      return t("skip.contains", { pattern: s.pattern });
    case "doesNotContain":
      return t("skip.doesNotContain", { pattern: s.pattern });
    case "protectedRegionDamaged":
      return t("skip.protected");
  }
}

export const session = new Session();
