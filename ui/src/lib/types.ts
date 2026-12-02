// Mirrors of the serde types in crates/awb-core. Keep in sync.

export type MatchMode = "regex" | "plain";

export type RuleScope =
  | { kind: "everywhere" }
  | { kind: "outsideTemplates" }
  | { kind: "insideTemplates" }
  | { kind: "sections"; headings: string; includeLead: boolean };

export type ConditionSubject = "title" | "text" | "namespace" | "category" | "template" | "lua";
export type ConditionOp = "contains" | "notContains" | "matches" | "notMatches" | "equals" | "notEquals";

export interface Condition {
  subject: ConditionSubject;
  op: ConditionOp;
  value: string;
}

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
  scope: RuleScope;
  namespaces: number[];
  conditions: Condition[];
}

export interface RuleSet {
  name: string;
  description: string;
  tags: string[];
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
  active: boolean;
}

export interface ProtectOptions {
  comments: boolean;
  nowiki: boolean;
  code: boolean;
  math: boolean;
}

export interface SkipOptions {
  ifNoChange: boolean;
  ifOnlyGenfixes: boolean;
  ifInUse: boolean;
  inUseTemplates: string[];
  respectBots: boolean;
  ifWhitespaceOnly: boolean;
  ifContains: string | null;
  ifNotContains: string | null;
}

export interface GenfixOptions {
  enabled: boolean;
  fixes: Record<string, boolean>;
}

export interface Plugin {
  name: string;
  enabled: boolean;
  code: string;
}

export interface ProcessOptions {
  protect: ProtectOptions;
  skip: SkipOptions;
  genfixes: GenfixOptions;
  plugins: Plugin[];
  diffContext: number;
}

export interface FixInfo {
  id: string;
  langs: string[];
  defaultOn: boolean;
}

export interface FixHit {
  id: string;
  count: number;
  summary: string;
}

export interface Notice {
  fix: string;
  code: string;
  detail: string;
}

export type SkipReason =
  | { kind: "noChange" }
  | { kind: "whitespaceOnly" }
  | { kind: "onlyGenfixes" }
  | { kind: "plugin"; plugin: string; reason: string }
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
  fixHits: FixHit[];
  pluginHits: string[];
  notices: Notice[];
  pluginLog: string[];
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

export interface SiteContext {
  lang: string;
  host: string;
  namespaces: { id: number; names: string[] }[];
}

export interface PageContext {
  title: string;
  namespace: number;
  categories: string[];
  templates: string[];
  username: string | null;
  site: SiteContext;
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

export interface RegexTestRequest {
  pattern: string;
  replacement: string;
  text: string;
  mode: MatchMode;
  caseSensitive: boolean;
  multiline: boolean;
  dotAll: boolean;
}

export interface RegexGroup {
  index: number;
  name: string | null;
  start: number | null;
  end: number | null;
  text: string | null;
}

export interface RegexMatch {
  start: number;
  end: number;
  text: string;
  groups: RegexGroup[];
}

export interface RegexTestResult {
  matches: RegexMatch[];
  truncated: boolean;
  replaced: string;
  replacements: number;
  error: string | null;
  elapsedMs: number;
}

export interface ImportedSettings {
  rules: RuleSet;
  skip: {
    ifNoChange: boolean | null;
    ifInUse: boolean | null;
    ifWhitespaceOnly: boolean | null;
    ifOnlyGenfixes: boolean | null;
    skipRedirects: boolean | null;
    skipMissing: boolean | null;
    ifContains: string | null;
    ifNotContains: string | null;
  };
  summary: string | null;
  minor: boolean | null;
  genfixes: boolean | null;
  titles: string[];
  advancedSkipped: number;
}

export interface StopStatus {
  hasNewMessages: boolean;
  stopPageRevision: number | null;
}

export interface CommandError {
  kind: string;
  code: string | null;
  message: string;
  params?: Record<string, string>;
}
