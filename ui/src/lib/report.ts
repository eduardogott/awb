// Dry-run reports: a self-contained HTML page and a CSV.
import type { ReportEntry } from "./session.svelte";

function esc(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

export interface ReportLabels {
  title: string;
  generated: string;
  page: string;
  outcome: string;
  detail: string;
  summary: string;
  change: string;
  skip: string;
  error: string;
  totals: string;
}

export function reportHtml(entries: ReportEntry[], meta: { wiki: string; ruleset: string; lang: string }, l: ReportLabels): string {
  const count = (o: ReportEntry["outcome"]) => entries.filter((e) => e.outcome === o).length;
  const rows = entries
    .map((e, i) => {
      const diff = e.diffText
        ? `<details><summary>+${e.linesAdded} −${e.linesRemoved} (${e.bytesDelta > 0 ? "+" : ""}${e.bytesDelta} B)</summary><pre>${e.diffText
            .split("\n")
            .map((line) => `<span class="${line.startsWith("+ ") ? "ins" : line.startsWith("- ") ? "del" : "eq"}">${esc(line) || " "}</span>`)
            .join("")}</pre></details>`
        : "";
      return `<tr class="${e.outcome}"><td>${i + 1}</td><td>${esc(e.title)}</td><td>${esc(l[e.outcome])}</td><td>${esc(e.detail || e.summary)}${diff}</td></tr>`;
    })
    .join("\n");
  return `<!doctype html>
<html lang="${esc(meta.lang)}"><head><meta charset="utf-8"><title>${esc(l.title)}</title>
<style>
body{font:14px/1.5 system-ui,sans-serif;margin:24px;color:#1c2330;background:#fff}
h1{font-size:20px}table{border-collapse:collapse;width:100%}td,th{border-bottom:1px solid #dde1e7;padding:6px 8px;text-align:left;vertical-align:top}
tr.skip td{color:#5d6878}tr.error td:nth-child(3){color:#c92a2a}pre{font:12px/1.5 ui-monospace,monospace;white-space:pre-wrap;background:#f6f7f9;padding:8px;border-radius:6px}
pre span{display:block}.ins{background:#e6f6ea}.del{background:#fdecec}summary{cursor:pointer;color:#3b5bdb}
@media (prefers-color-scheme:dark){body{background:#0f1218;color:#e4e8ef}td,th{border-color:#2a303c}pre{background:#161a22}.ins{background:#14301d}.del{background:#3a191b}}
</style></head><body>
<h1>${esc(l.title)}</h1>
<p>${esc(meta.wiki)} · ${esc(meta.ruleset)} · ${esc(l.generated)} ${esc(new Date().toLocaleString(meta.lang === "pt" ? "pt-BR" : "en-US"))}</p>
<p><strong>${esc(l.totals)}</strong> ${esc(l.change)}: ${count("change")} · ${esc(l.skip)}: ${count("skip")} · ${esc(l.error)}: ${count("error")}</p>
<table><thead><tr><th>#</th><th>${esc(l.page)}</th><th>${esc(l.outcome)}</th><th>${esc(l.detail)}</th></tr></thead>
<tbody>
${rows}
</tbody></table></body></html>
`;
}

export function reportCsv(entries: ReportEntry[]): string {
  const q = (s: string | number) => `"${String(s).replace(/"/g, '""')}"`;
  const head = ["title", "outcome", "detail", "summary", "lines_added", "lines_removed", "bytes_delta"].join(",");
  const rows = entries.map((e) =>
    [e.title, e.outcome, e.detail, e.summary, e.linesAdded, e.linesRemoved, e.bytesDelta].map(q).join(","),
  );
  return [head, ...rows].join("\r\n") + "\r\n";
}
