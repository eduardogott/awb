// Typed wrappers around the Tauri commands in src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import { t } from "./i18n/index.svelte";
import type {
  CommandError,
  Diff,
  EditRequest,
  EditResult,
  FixInfo,
  ImportedSettings,
  RegexTestRequest,
  RegexTestResult,
  StopStatus,
  Login,
  Page,
  PageContext,
  PageListSource,
  ProcessOptions,
  ProcessResult,
  Rule,
  RuleError,
  RuleSet,
  SiteInfo,
} from "./types";

export const api = {
  connect: (wiki: string) => invoke<SiteInfo>("connect", { wiki }),
  login: (username: string, password: string, remember: boolean) =>
    invoke<Login>("login", { username, password, remember }),
  savedLogin: () => invoke<string | null>("saved_login"),
  loginSaved: () => invoke<Login>("login_saved"),
  forgetLogin: () => invoke<void>("forget_login"),
  logout: () => invoke<void>("logout"),
  buildList: (source: PageListSource, limit: number) => invoke<string[]>("build_list", { source, limit }),
  parseTitles: (text: string) => invoke<string[]>("parse_titles", { text }),
  loadPage: (title: string) => invoke<Page>("load_page", { title }),
  preview: (text: string, rules: RuleSet, options: ProcessOptions, context: PageContext | null) =>
    invoke<ProcessResult>("preview", { text, rules, options, context }),
  diffTexts: (old: string, next: string, context?: number) => invoke<Diff>("diff_texts", { old, new: next, context }),
  validateRule: (rule: Rule) => invoke<RuleError | null>("validate_rule", { rule }),
  savePage: (request: EditRequest) => invoke<EditResult>("save_page", { request }),
  genfixList: () => invoke<FixInfo[]>("genfix_list"),
  regexTest: (request: RegexTestRequest) => invoke<RegexTestResult>("regex_test", { request }),
  undoEdit: (title: string, revision: number, summary: string, bot: boolean) =>
    invoke<EditResult>("undo_edit", { title, revision, summary, bot }),
  stopCheck: (stopPage: string | null) => invoke<StopStatus>("stop_check", { stopPage }),
  importAwbSettings: (path: string) => invoke<ImportedSettings>("import_awb_settings", { path }),
  writeTextFile: (path: string, contents: string) => invoke<void>("write_text_file", { path, contents }),
  storeRead: (name: string) => invoke<string | null>("store_read", { name }),
  storeWrite: (name: string, contents: string) => invoke<void>("store_write", { name, contents }),
  storeDelete: (name: string) => invoke<void>("store_delete", { name }),
  storeList: (dir: string) => invoke<string[]>("store_list", { dir }),
  storeLocation: () => invoke<string>("store_location"),
  readRuleset: (path: string) => invoke<RuleSet>("read_ruleset", { path }),
  writeRuleset: (path: string, rules: RuleSet) => invoke<void>("write_ruleset", { path, rules }),
};

/** A user-facing message for a command error, in the current language. */
export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (!e || typeof e !== "object" || !("message" in e)) return String(e);
  const err = e as CommandError;
  const p = err.params ?? {};
  switch (err.kind) {
    case "notApproved":
      return t("error.notApproved", { user: p.user ?? "", page: p.page ?? "" });
    case "accessUnverified":
      return t("error.accessUnverified", { detail: p.detail ?? "" });
    case "botModeNotApproved":
      return t("error.botModeNotApproved");
    case "notLoggedIn":
      return t("error.notLoggedIn");
    case "notConnected":
      return t("error.notConnected");
    case "secureStorage":
      return t("error.secureStorage", { detail: p.detail ?? err.message });
    case "noSavedLogin":
      return t("error.noSavedLogin");
    case "login":
      return t("error.loginFailed", { detail: p.detail ?? err.message });
    case "network":
      return t("error.network", { detail: p.detail ?? err.message });
    case "edit":
      return t("error.editFailed", { detail: p.detail ?? err.message });
    default:
      return err.message;
  }
}

export function errorKind(e: unknown): string | null {
  return e && typeof e === "object" && "kind" in e ? String((e as CommandError).kind) : null;
}
