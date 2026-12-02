#!/usr/bin/env node
// Keeps the awb-rs version in sync everywhere it appears.
//
//   npm run version:check          → fails if any place disagrees, or if
//                                    CHANGELOG.md has no entry for the version
//   npm run version:bump -- 0.2.0  → writes 0.2.0 everywhere and adds a
//                                    CHANGELOG.md entry to fill in
//
// Scheme: semantic versioning, 0.MINOR.PATCH until 1.0 — a new feature bumps
// MINOR, a fix bumps PATCH (same as AjustesPlus and Atalaia).
//
// Places: Cargo.toml ([workspace.package] version, inherited by both crates),
// package.json (+ package-lock.json), README.md, wiki/awb-rs.wiki (the infobox "versão").
// src-tauri/tauri.conf.json reads its version from package.json.

import { readFileSync, writeFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const file = (p) => join(root, p);
const read = (p) => readFileSync(file(p), "utf8");
const SEMVER = /^\d+\.\d+\.\d+$/;

const places = {
  "Cargo.toml": {
    get: (s) => s.match(/\[workspace\.package\][^[]*?\nversion = "([^"]+)"/)?.[1],
    set: (s, v) => s.replace(/(\[workspace\.package\][^[]*?\nversion = ")[^"]+(")/, `$1${v}$2`),
  },
  "package.json": {
    get: (s) => JSON.parse(s).version,
    set: (s, v) => s.replace(/("version":\s*")[^"]+(")/, `$1${v}$2`),
  },
  "package-lock.json": {
    get: (s) => {
      const j = JSON.parse(s);
      return j.version === j.packages?.[""]?.version ? j.version : `${j.version} / ${j.packages?.[""]?.version}`;
    },
    set: (s, v) => {
      const j = JSON.parse(s);
      j.version = v;
      if (j.packages?.[""]) j.packages[""].version = v;
      return JSON.stringify(j, null, 2) + "\n";
    },
  },
  "README.md": {
    get: (s) => s.match(/^Version \*\*([^*]+)\*\*/m)?.[1],
    set: (s, v) => s.replace(/^(Version \*\*)[^*]+(\*\*)/m, `$1${v}$2`),
  },
  "wiki/awb-rs.wiki": {
    get: (s) => s.match(/\|versão\s*=\s*\[[^\s\]]+ ([^\]]+)\]/)?.[1],
    set: (s, v) =>
      s.replace(/(\|versão\s*=\s*\[[^\s\]]+#)[^\s\]]*( )[^\]]+(\])/, `$1${anchor(v)}$2${v}$3`),
  },
};

// GitHub's anchor for "## 0.1.0 — 02/12/2026" is "010--02122026".
function anchor(v) {
  const heading = changelogHeading(v);
  return heading
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .replace(/\s/g, "-");
}

function today() {
  const d = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  return `${pad(d.getDate())}/${pad(d.getMonth() + 1)}/${d.getFullYear()}`;
}

function changelogHeading(v) {
  const line = read("CHANGELOG.md")
    .split("\n")
    .find((l) => l.startsWith(`## ${v} `));
  return (line ?? `## ${v} — ${today()}`).replace(/^##\s*/, "");
}

function check() {
  const found = Object.entries(places).map(([p, { get }]) => [p, get(read(p))]);
  const expected = found[0][1];
  let ok = SEMVER.test(expected ?? "");
  for (const [p, v] of found) {
    const good = v === expected;
    ok &&= good;
    console.log(`${good ? "✓" : "✗"} ${p}: ${v ?? "(not found)"}`);
  }
  const hasEntry = read("CHANGELOG.md").split("\n").some((l) => l.startsWith(`## ${expected} `));
  console.log(`${hasEntry ? "✓" : "✗"} CHANGELOG.md: entry for ${expected}`);
  if (!ok || !hasEntry) {
    console.error(`\nVersion mismatch. Fix it with: npm run version:bump -- ${expected}`);
    process.exit(1);
  }
  console.log(`\nawb-rs ${expected}`);
}

function bump(v) {
  if (!SEMVER.test(v ?? "")) {
    console.error("Usage: npm run version:bump -- <MAJOR.MINOR.PATCH>");
    process.exit(1);
  }
  const log = read("CHANGELOG.md");
  if (!log.split("\n").some((l) => l.startsWith(`## ${v} `))) {
    const entry = `## ${v} — ${today()}\n\n- (descreva as mudanças)\n\n`;
    const at = log.search(/^## /m);
    writeFileSync(file("CHANGELOG.md"), at === -1 ? `${log.trimEnd()}\n\n${entry}` : log.slice(0, at) + entry + log.slice(at));
    console.log(`+ CHANGELOG.md: added "## ${v}" — fill it in`);
  }
  for (const [p, { set }] of Object.entries(places)) {
    writeFileSync(file(p), set(read(p), v));
    console.log(`✓ ${p} → ${v}`);
  }
  try {
    execFileSync("cargo", ["update", "--workspace", "--offline"], { cwd: root, stdio: "ignore" });
    console.log("✓ Cargo.lock");
  } catch {
    console.log("! Cargo.lock not refreshed (run `cargo build` to update it)");
  }
  console.log(`\nNext: commit, then tag the release with  git tag v${v} && git push --tags`);
}

const [cmd, arg] = process.argv.slice(2);
if (cmd === "check") check();
else if (cmd === "bump") bump(arg);
else {
  console.error("Usage: node scripts/version.mjs check | bump <version>");
  process.exit(1);
}
