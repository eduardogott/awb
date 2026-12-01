// Typed wrappers around the Tauri commands in src-tauri/src/commands.rs.
import { invoke } from "@tauri-apps/api/core";
import type {
  CommandError,
  Diff,
  EditRequest,
  EditResult,
  Page,
  PageListSource,
  ProcessOptions,
  ProcessResult,
  Rule,
  RuleError,
  RuleSet,
  SiteInfo,
  UserInfo,
} from "./types";

export const api = {
  connect: (wiki: string) => invoke<SiteInfo>("connect", { wiki }),
  login: (username: string, password: string) => invoke<UserInfo>("login", { username, password }),
  logout: () => invoke<void>("logout"),
  buildList: (source: PageListSource, limit: number) => invoke<string[]>("build_list", { source, limit }),
  parseTitles: (text: string) => invoke<string[]>("parse_titles", { text }),
  loadPage: (title: string) => invoke<Page>("load_page", { title }),
  preview: (text: string, rules: RuleSet, options: ProcessOptions) =>
    invoke<ProcessResult>("preview", { text, rules, options }),
  diffTexts: (old: string, next: string, context?: number) => invoke<Diff>("diff_texts", { old, new: next, context }),
  validateRule: (rule: Rule) => invoke<RuleError | null>("validate_rule", { rule }),
  savePage: (request: EditRequest) => invoke<EditResult>("save_page", { request }),
  readRuleset: (path: string) => invoke<RuleSet>("read_ruleset", { path }),
  writeRuleset: (path: string, rules: RuleSet) => invoke<void>("write_ruleset", { path, rules }),
};

export function errorMessage(e: unknown): string {
  if (typeof e === "string") return e;
  if (e && typeof e === "object" && "message" in e) return String((e as CommandError).message);
  return String(e);
}

export function errorKind(e: unknown): string | null {
  return e && typeof e === "object" && "kind" in e ? String((e as CommandError).kind) : null;
}
