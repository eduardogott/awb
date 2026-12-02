import { api, errorKind, errorMessage } from "./api";
import { t, tn } from "./i18n/index.svelte";
import { plugins } from "./plugins.svelte";
import type { Access, Diff, Login, Page, PageContext, PageListSource, ProcessOptions, ProcessResult, Rule, RuleSet, SiteInfo, UserInfo } from "./types";

export type ItemStatus = "pending" | "current" | "saved" | "skipped" | "error" | "checked";

/** review: a person confirms each save; dryRun: nothing is saved, a report is
 * built; bot: unattended saving (approved bot accounts only). */
export type RunMode = "review" | "dryRun" | "bot";

export interface ReportEntry {
  title: string;
  outcome: "change" | "skip" | "error";
  detail: string;
  summary: string;
  linesAdded: number;
  linesRemoved: number;
  bytesDelta: number;
  diffText: string;
}

export interface AutomationPrefs {
  /** Bot mode throttle. */
  editsPerMinute: number;
  /** Stop a bot run after this many saves (0 = no limit). */
  maxEdits: number;
  /** Pause when the account gets a talk-page message. */
  checkTalk: boolean;
  /** Pause when this page changes (empty = none). */
  stopPage: string;
}

const defaultAutomation: AutomationPrefs = { editsPerMinute: 6, maxEdits: 0, checkTalk: true, stopPage: "" };

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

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
    scope: { kind: "everywhere" },
    namespaces: [],
    conditions: [],
    ...partial,
  };
}

function defaultRuleset(): RuleSet {
  return {
    name: t("defaults.setName"),
    description: "",
    tags: [],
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
      ifOnlyGenfixes: true,
      ifInUse: true,
      inUseTemplates: ["Em uso", "Emuso", "Em edição", "Em construção", "In use", "Inuse", "In creation", "Under construction"],
      respectBots: true,
      ifWhitespaceOnly: false,
      ifContains: null,
      ifNotContains: null,
    },
    genfixes: { enabled: true, fixes: {} },
    plugins: [],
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
  automation = $state<AutomationPrefs>(load("automation", defaultAutomation));

  // Work queue
  items = $state<ListItem[]>([]);
  currentIndex = $state(-1);
  running = $state(false);
  mode = $state<RunMode>("review");
  /** Why the last run was stopped automatically (emergency stop, limits). */
  stopNotice = $state<string | null>(null);
  report = $state<ReportEntry[]>([]);
  lastSave = $state<{ title: string; revisionId: number; index: number } | null>(null);
  private runEdits = 0;
  private lastSaveAt = 0;
  private stopBaseline: number | null = null;
  private stopTimer: ReturnType<typeof setInterval> | null = null;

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
    const c = { pending: 0, saved: 0, skipped: 0, error: 0, checked: 0, total: this.items.length };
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
    !!this.user &&
      !!this.page &&
      !!this.result &&
      this.busy === null &&
      this.mode !== "dryRun" &&
      this.currentText !== this.page.content,
  );

  botAllowed = $derived(!!this.access?.botMode);

  contextFor(page: Page): PageContext {
    const site = this.site;
    let host = "";
    try {
      host = site ? new URL(site.mainPageUrl).host : "";
    } catch {
      /* no URL */
    }
    return {
      title: page.title,
      namespace: page.namespace,
      categories: page.categories ?? [],
      templates: page.templates ?? [],
      username: this.user?.name ?? null,
      site: {
        lang: site?.lang ?? "",
        host,
        namespaces: (site?.namespaces ?? []).map((n) => ({
          id: n.id,
          names: [n.name, n.canonical ?? "", ...n.aliases].filter(Boolean),
        })),
      },
    };
  }

  private optionsForPreview(): ProcessOptions {
    return { ...$state.snapshot(this.options), plugins: plugins.enabledPlugins() };
  }

  private preview(page: Page) {
    return api.preview(page.content, $state.snapshot(this.ruleset), this.optionsForPreview(), this.contextFor(page));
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

  setMode(mode: RunMode) {
    if (mode === "bot" && !this.botAllowed) return;
    this.stop();
    this.mode = mode;
    if (mode === "bot") this.prefs.markBot = true;
  }

  start() {
    if (!this.site) {
      this.notify("warn", t("log.connectFirst"));
      return;
    }
    if ((this.mode === "bot" || this.mode === "review") && !this.user) {
      this.notify("warn", t("error.notLoggedIn"));
      return;
    }
    if (this.mode === "bot" && !this.botAllowed) this.mode = "review";
    if (this.mode === "dryRun") this.report = [];
    if (this.items.some((i) => i.status === "checked")) {
      // Pages checked by an earlier dry run are still to do (or to check again).
      this.items = this.items.map((i) => (i.status === "checked" ? { ...i, status: "pending" as const, note: undefined } : i));
    }
    this.stopNotice = null;
    this.runEdits = 0;
    if (this.mode !== "review" && this.currentIndex >= 0) {
      // Dry and bot runs process the open page too.
      if (this.items[this.currentIndex]?.status === "current") this.setStatus(this.currentIndex, "pending");
      this.currentIndex = -1;
      this.clearPage();
    }
    this.running = true;
    void this.startStopWatch();
    if (!this.page || this.mode !== "review") void this.advance();
  }

  stop() {
    this.running = false;
    if (this.stopTimer) clearInterval(this.stopTimer);
    this.stopTimer = null;
  }

  // ── Emergency stop ────────────────────────────────────────────────────────

  private async startStopWatch() {
    if (this.mode === "dryRun" || !this.user) return;
    const stopPage = this.automation.stopPage.trim() || null;
    try {
      this.stopBaseline = (await api.stopCheck(stopPage)).stopPageRevision;
    } catch {
      this.stopBaseline = null;
    }
    if (this.stopTimer) clearInterval(this.stopTimer);
    this.stopTimer = setInterval(() => void this.emergencyCheck(), 60_000);
  }

  /** True when the run must stop (and stops it). */
  async emergencyCheck(): Promise<boolean> {
    if (!this.running || this.mode === "dryRun" || !this.user) return false;
    const stopPage = this.automation.stopPage.trim() || null;
    if (!this.automation.checkTalk && !stopPage) return false;
    try {
      const st = await api.stopCheck(stopPage);
      let reason: string | null = null;
      if (this.automation.checkTalk && st.hasNewMessages) reason = t("stop.newMessages");
      else if (stopPage && st.stopPageRevision !== this.stopBaseline) reason = t("stop.stopPage", { page: stopPage });
      if (reason) {
        this.stop();
        this.stopNotice = reason;
        this.notify("warn", reason);
        return true;
      }
    } catch {
      /* a failed check must not stop the run by itself */
    }
    return false;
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

  /** Work through the pending pages. In review mode this stops at the first
   * page with changes; in dry-run and bot modes it keeps going. */
  async advance() {
    this.clearPage();
    while (this.running) {
      const next = this.items.findIndex((i, idx) => i.status === "pending" && idx !== this.currentIndex);
      if (next === -1) {
        this.stop();
        this.currentIndex = -1;
        this.notify("success", this.mode === "dryRun" ? t("log.dryRunFinished") : t("log.listFinished"));
        return;
      }
      const ready = await this.open(next);
      if (!ready) continue;
      if (this.mode === "review") return;
      if (this.mode === "dryRun") {
        this.recordReport(next, "change");
        this.setStatus(next, "checked", t("note.wouldChange"));
        this.clearPage();
        continue;
      }
      // Bot mode.
      if (!(await this.botSave())) return;
    }
  }

  private async botSave(): Promise<boolean> {
    const { editsPerMinute, maxEdits } = this.automation;
    const interval = 60_000 / Math.max(0.5, editsPerMinute);
    const wait = this.lastSaveAt + interval - Date.now();
    for (let waited = 0; waited < wait && this.running; waited += 250) await sleep(250);
    if (!this.running) return false;
    if (await this.emergencyCheck()) return false;
    const ok = await this.saveCurrent();
    if (!ok) {
      this.stop();
      return false;
    }
    this.runEdits++;
    if (maxEdits > 0 && this.runEdits >= maxEdits) {
      this.stop();
      this.stopNotice = t("stop.maxEdits", { count: maxEdits });
      this.notify("info", this.stopNotice);
      return false;
    }
    this.clearPage();
    return true;
  }

  private recordReport(index: number, outcome: ReportEntry["outcome"], detail = "") {
    const item = this.items[index];
    const r = this.result;
    const diffText = (r?.diff.hunks ?? [])
      .map((h) =>
        h.lines
          .map((l) => (l.kind === "insert" ? "+ " : l.kind === "delete" ? "- " : "  ") + l.segments.map((s) => s.text).join(""))
          .join("\n"),
      )
      .join("\n…\n");
    this.report = [
      ...this.report,
      {
        title: item?.title ?? "",
        outcome,
        detail,
        summary: outcome === "change" ? this.fullSummary : "",
        linesAdded: r?.diff.stats.linesAdded ?? 0,
        linesRemoved: r?.diff.stats.linesRemoved ?? 0,
        bytesDelta: r?.diff.stats.bytesDelta ?? 0,
        diffText: outcome === "change" ? diffText : "",
      },
    ];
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
      const skipAs = (note: string) => {
        if (this.mode === "dryRun") {
          this.recordReport(index, "skip", note);
          this.setStatus(index, "checked", note);
        } else {
          this.setStatus(index, "skipped", note);
        }
        return false;
      };
      if (!page.exists && this.prefs.skipMissing) return skipAs(t("note.missing"));
      if (page.redirect && this.prefs.skipRedirects) return skipAs(t("note.redirect"));
      const result = await this.preview(page);
      if (result.skip && this.running) return skipAs(describeSkip(result.skip));
      this.page = page;
      this.result = result;
      return true;
    } catch (e) {
      this.setStatus(index, "error", errorMessage(e));
      if (this.mode === "dryRun") this.recordReport(index, "error", errorMessage(e));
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
      const result = await this.preview(page);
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

  /** Save, then move on (review mode). */
  async save() {
    if (!(await this.saveCurrent())) return;
    if (this.running) await this.advance();
    else this.clearPage();
  }

  /** Save the open page. Returns false if nothing was saved. */
  async saveCurrent(): Promise<boolean> {
    const page = this.page;
    const index = this.currentIndex;
    if (!page || !this.canSave) return false;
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
      this.lastSaveAt = Date.now();
      if (res.newRevisionId && !res.noChange) this.lastSave = { title: page.title, revisionId: res.newRevisionId, index };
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
      return false;
    } finally {
      this.busy = null;
    }
    return true;
  }

  /** Undo the last save (your own revision). */
  async undoLast() {
    const last = this.lastSave;
    if (!last || this.busy) return;
    const pt = (this.site?.lang ?? "").startsWith("pt");
    const summary = pt
      ? `Desfeita a edição ${last.revisionId} (awb-rs)`
      : `Undo revision ${last.revisionId} (awb-rs)`;
    this.busy = "saving";
    try {
      await api.undoEdit(last.title, last.revisionId, summary, this.prefs.markBot);
      const idx = this.items.findIndex((i) => i.title === last.title);
      if (idx >= 0) this.setStatus(idx, "pending", t("note.undone"));
      this.lastSave = null;
      this.notify("success", t("log.undone", { title: last.title }));
    } catch (e) {
      this.notify("error", t("log.undoFailed", { title: last.title, error: errorMessage(e) }));
    } finally {
      this.busy = null;
    }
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
    case "onlyGenfixes":
      return t("skip.onlyGenfixes");
    case "plugin":
      return t("skip.plugin", { plugin: s.plugin, reason: s.reason });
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
