// Explains a regex token by token (regex101-style), for the workbench.
// Covers the syntax fancy-regex supports; anything unusual falls back to "literal".
import type { MessageKey } from "./i18n/en";

export interface Piece {
  token: string;
  key: MessageKey;
  params?: Record<string, string | number>;
  depth: number;
}

const ESCAPES: Record<string, MessageKey> = {
  d: "rx.digit",
  D: "rx.notDigit",
  w: "rx.word",
  W: "rx.notWord",
  s: "rx.space",
  S: "rx.notSpace",
  b: "rx.wordBoundary",
  B: "rx.notWordBoundary",
  A: "rx.textStart",
  z: "rx.textEnd",
  Z: "rx.textEnd",
  n: "rx.newline",
  t: "rx.tab",
  r: "rx.carriageReturn",
};

export function explain(pattern: string): Piece[] {
  const out: Piece[] = [];
  let depth = 0;
  let group = 0;
  let i = 0;
  const push = (token: string, key: MessageKey, params?: Piece["params"]) => out.push({ token, key, params, depth });

  while (i < pattern.length) {
    const c = pattern[i]!;
    const rest = pattern.slice(i);

    // Quantifiers attach to the previous piece.
    const q = /^(\*|\+|\?|\{(\d+)(,(\d*))?\})([?+]?)/.exec(rest);
    const prev = out[out.length - 1];
    if (q && prev && prev.key !== "rx.or" && prev.key !== "rx.flags" && !prev.token.startsWith("(")) {
      const [whole, sym, min, comma, max, mod] = q;
      let key: MessageKey;
      let params: Piece["params"] = {};
      if (sym === "*") key = "rx.zeroOrMore";
      else if (sym === "+") key = "rx.oneOrMore";
      else if (sym === "?") key = "rx.optional";
      else if (!comma) ((key = "rx.exactly"), (params = { n: min! }));
      else if (!max) ((key = "rx.atLeast"), (params = { n: min! }));
      else ((key = "rx.between"), (params = { n: min!, m: max }));
      push(whole, key, params);
      if (mod === "?") out[out.length - 1]!.key = (key + "Lazy") as MessageKey;
      if (mod === "+") out[out.length - 1]!.key = (key + "Possessive") as MessageKey;
      i += whole.length;
      continue;
    }

    if (c === "\\") {
      const next = pattern[i + 1] ?? "";
      let m: RegExpExecArray | null;
      if ((m = /^\\k<([^>]+)>/.exec(rest))) {
        push(m[0], "rx.backrefNamed", { name: m[1]! });
        i += m[0].length;
      } else if ((m = /^\\(\d+)/.exec(rest))) {
        push(m[0], "rx.backref", { n: m[1]! });
        i += m[0].length;
      } else if ((m = /^\\[pP]\{([^}]+)\}/.exec(rest))) {
        push(m[0], next === "P" ? "rx.notUnicodeClass" : "rx.unicodeClass", { name: m[1]! });
        i += m[0].length;
      } else if ((m = /^\\x\{?([0-9a-fA-F]+)\}?|^\\u([0-9a-fA-F]{4})/.exec(rest))) {
        push(m[0], "rx.codepoint", { code: (m[1] ?? m[2])!.toUpperCase() });
        i += m[0].length;
      } else if (ESCAPES[next]) {
        push(c + next, ESCAPES[next]!);
        i += 2;
      } else {
        push(c + next, "rx.literal", { text: next });
        i += 2;
      }
      continue;
    }

    if (c === "[") {
      // Character class, honouring escapes and a leading "]".
      let j = i + 1;
      if (pattern[j] === "^") j++;
      if (pattern[j] === "]") j++;
      while (j < pattern.length && pattern[j] !== "]") j += pattern[j] === "\\" ? 2 : 1;
      const token = pattern.slice(i, j + 1);
      const negated = token.startsWith("[^");
      push(token, negated ? "rx.notClass" : "rx.class", { set: token.slice(negated ? 2 : 1, -1) });
      i = j + 1;
      continue;
    }

    if (c === "(") {
      let m: RegExpExecArray | null;
      if ((m = /^\(\?P?<([A-Za-z_][\w]*)>/.exec(rest))) {
        group++;
        push(m[0], "rx.namedGroup", { name: m[1]!, n: group });
      } else if ((m = /^\(\?(<=|<!|=|!|>|:)/.exec(rest))) {
        const keys: Record<string, MessageKey> = {
          "<=": "rx.lookbehind",
          "<!": "rx.negLookbehind",
          "=": "rx.lookahead",
          "!": "rx.negLookahead",
          ">": "rx.atomic",
          ":": "rx.nonCapturing",
        };
        push(m[0], keys[m[1]!]!);
      } else if ((m = /^\(\?([imsxU-]+)\)/.exec(rest))) {
        push(m[0], "rx.flags", { flags: m[1]! });
        i += m[0].length;
        continue;
      } else if ((m = /^\(\?([imsxU-]+):/.exec(rest))) {
        push(m[0], "rx.flagGroup", { flags: m[1]! });
      } else {
        group++;
        m = /^\(/.exec(rest)!;
        push("(", "rx.group", { n: group });
      }
      i += m[0].length;
      depth++;
      continue;
    }

    if (c === ")") {
      depth = Math.max(0, depth - 1);
      push(")", "rx.groupEnd");
      i++;
      continue;
    }

    if (c === "|") {
      push("|", "rx.or");
      i++;
      continue;
    }
    if (c === ".") {
      push(".", "rx.any");
      i++;
      continue;
    }
    if (c === "^") {
      push("^", "rx.start");
      i++;
      continue;
    }
    if (c === "$") {
      push("$", "rx.end");
      i++;
      continue;
    }

    // Run of literal characters (stopping before one that a quantifier applies to).
    let j = i;
    while (j < pattern.length && !"\\[]().|^$*+?{".includes(pattern[j]!)) j++;
    if (j > i + 1 && /^[*+?{]/.test(pattern.slice(j))) j--;
    if (j === i) j = i + 1;
    push(pattern.slice(i, j), "rx.literal", { text: pattern.slice(i, j) });
    i = j;
  }
  return out;
}
