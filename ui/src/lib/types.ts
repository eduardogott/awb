// Mirrors of the serde types in crates/awb-core. Keep in sync.

export type MatchMode = "regex" | "plain";

export interface Rule {
  id: string;
  name: string;
  enabled: boolean;
  find: string;
  replace: string;
  mode: MatchMode;
  caseSensitive: boolean;
  multiline: boolean;
  dotAll: boolean;
  maxReplacements: number;
  comment: string;
}

export interface RuleSet {
  name: string;
  description: string;
  rules: Rule[];
}

export interface RuleError {
  ruleId: string;
  message: string;
}

export interface RuleHit {
  ruleId: string;
  label: string;
  replacements: number;
  error: string | null;
}

export interface ProtectOptions {
  comments: boolean;
  nowiki: boolean;
  code: boolean;
  math: boolean;
}

export interface SkipOptions {
  ifNoChange: boolean;
  ifInUse: boolean;
  inUseTemplates: string[];
  respectBots: boolean;
  ifWhitespaceOnly: boolean;
  ifContains: string | null;
  ifNotContains: string | null;
}

export interface ProcessOptions {
  protect: ProtectOptions;
  skip: SkipOptions;
  diffContext: number;
}

export type SkipReason =
  | { kind: "noChange" }
  | { kind: "whitespaceOnly" }
  | { kind: "inUse"; template: string }
  | { kind: "botsDenied"; template: string }
  | { kind: "contains"; pattern: string }
  | { kind: "doesNotContain"; pattern: string }
  | { kind: "protectedRegionDamaged"; message: string };

export interface Segment {
  text: string;
  emphasized: boolean;
}

export interface DiffLine {
  kind: "equal" | "insert" | "delete";
  oldLine: number | null;
  newLine: number | null;
  segments: Segment[];
}

export interface Hunk {
  oldStart: number;
  newStart: number;
  lines: DiffLine[];
}

export interface Diff {
  hunks: Hunk[];
  stats: { linesAdded: number; linesRemoved: number; bytesDelta: number };
}

export interface ProcessResult {
  newText: string;
  changed: boolean;
  hits: RuleHit[];
  ruleErrors: RuleError[];
  skip: SkipReason | null;
  autoSummary: string;
  protectedRegions: number;
  diff: Diff;
}

export interface Namespace {
  id: number;
  name: string;
  canonical: string | null;
  aliases: string[];
}

export interface SiteInfo {
  siteName: string;
  generator: string;
  mainPageUrl: string;
  lang: string;
  namespaces: Namespace[];
}

export interface UserInfo {
  id: number;
  name: string;
  anonymous: boolean;
  groups: string[];
  rights: string[];
  editCount: number;
}

export type AccessReason =
  | "noCheckPage"
  | "allUsersEnabled"
  | "allUsersUserMode"
  | "administrator"
  | "listedAsBot"
  | "listedAsUser"
  | "notListed";

export interface Access {
  allowed: boolean;
  /** Approved for bot mode on the CheckPage and holds the `bot` right. */
  botMode: boolean;
  reason: AccessReason;
}

export interface Login {
  user: UserInfo;
  access: Access;
  /** Set when "remember" was asked for but the system keychain refused. */
  rememberError?: string | null;
}

export interface PageContext {
  title: string;
  namespace: number;
  categories: string[];
  templates: string[];
  username: string | null;
}

export interface Page {
  title: string;
  namespace: number;
  exists: boolean;
  redirect: boolean;
  content: string;
  contentModel: string | null;
  revisionId: number | null;
  baseTimestamp: string | null;
  startTimestamp: string | null;
  categories: string[];
  templates: string[];
}

export interface EditRequest {
  title: string;
  text: string;
  summary: string;
  minor: boolean;
  bot: boolean;
  baseTimestamp: string | null;
  startTimestamp: string | null;
  noCreate: boolean;
}

export interface EditResult {
  title: string;
  noChange: boolean;
  oldRevisionId: number | null;
  newRevisionId: number | null;
  newTimestamp: string | null;
}

export type PageListSource =
  | { kind: "category"; name: string; depth: number }
  | { kind: "search"; query: string; namespaces: number[] }
  | { kind: "prefix"; prefix: string; namespace: number }
  | { kind: "linksOn"; title: string }
  | { kind: "whatLinksHere"; title: string }
  | { kind: "transclusions"; template: string }
  | { kind: "userContributions"; user: string }
  | { kind: "manual"; titles: string[] };

export interface CommandError {
  kind: string;
  code: string | null;
  message: string;
  params?: Record<string, string>;
}
