<script lang="ts">
  import { untrack } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import { formatNumber, t, tn } from "../lib/i18n/index.svelte";
  import { explain } from "../lib/regex-explain";
  import { newRule, session } from "../lib/session.svelte";
  import type { MatchMode, RegexTestResult, Rule } from "../lib/types";

  let { rule, onapply, onclose }: { rule: Rule | null; onapply?: (r: Rule) => void; onclose: () => void } = $props();

  let dialog: HTMLDialogElement;
  // Editable copies of the rule as it was when the workbench opened.
  const initial = untrack(() => rule);
  let pattern = $state(initial?.find ?? "");
  let replacement = $state(initial?.replace ?? "");
  let mode = $state<MatchMode>(initial?.mode ?? "regex");
  let caseSensitive = $state(initial?.caseSensitive ?? true);
  let multiline = $state(initial?.multiline ?? false);
  let dotAll = $state(initial?.dotAll ?? false);
  let text = $state(session.page?.content ?? loadSample());
  let result = $state<RegexTestResult | null>(null);
  let selected = $state(0);
  let tab = $state<"matches" | "replace" | "explain">("matches");

  function loadSample(): string {
    try {
      return localStorage.getItem("awb-rs:testerSample") ?? "";
    } catch {
      return "";
    }
  }

  $effect(() => {
    dialog.showModal();
  });

  $effect(() => {
    const req = { pattern, replacement, text, mode, caseSensitive, multiline, dotAll };
    const timer = setTimeout(async () => {
      try {
        result = await api.regexTest(req);
        selected = 0;
      } catch (e) {
        result = { matches: [], truncated: false, replaced: text, replacements: 0, error: errorMessage(e), elapsedMs: 0 };
      }
      try {
        localStorage.setItem("awb-rs:testerSample", text.slice(0, 200_000));
      } catch {
        /* ignore */
      }
    }, 150);
    return () => clearTimeout(timer);
  });

  // Text split into plain and matched runs for highlighting.
  const runs = $derived.by(() => {
    const out: { text: string; match: number | null }[] = [];
    let last = 0;
    (result?.matches ?? []).forEach((m, i) => {
      if (m.start > last) out.push({ text: text.slice(last, m.start), match: null });
      out.push({ text: text.slice(m.start, m.end) || "∅", match: i });
      last = m.end;
    });
    out.push({ text: text.slice(last), match: null });
    return out;
  });

  const pieces = $derived(mode === "regex" ? explain(pattern) : []);
  const current = $derived(result?.matches[selected]);

  function apply() {
    const r: Rule = { ...(rule ?? newRule()), find: pattern, replace: replacement, mode, caseSensitive, multiline, dotAll };
    if (onapply) onapply(r);
    else session.ruleset.rules.push(r);
    dialog.close();
  }
</script>

<dialog bind:this={dialog} {onclose} class="tester">
  <header>
    <h2>{t("tester.title")}</h2>
    <button class="btn ghost small icon" onclick={() => dialog.close()} aria-label={t("settings.close")}>✕</button>
  </header>

  <div class="inputs">
    <label class="field">
      <span>{t("rule.find")}</span>
      <input class="mono" type="text" bind:value={pattern} spellcheck="false" placeholder={t("rule.findRegexPlaceholder")} />
    </label>
    <label class="field">
      <span>{t("rule.replace")}</span>
      <input class="mono" type="text" bind:value={replacement} spellcheck="false" placeholder="$1, $&#123;name&#125;, $&amp;" />
    </label>
    <div class="flags">
      <button class="flag" class:on={mode === "regex"} onclick={() => (mode = mode === "regex" ? "plain" : "regex")} title={t("rule.flagRegex")}>.*</button>
      <button class="flag" class:on={caseSensitive} onclick={() => (caseSensitive = !caseSensitive)} title={t("rule.flagCase")}>Aa</button>
      <button class="flag" class:on={multiline} onclick={() => (multiline = !multiline)} title={t("rule.flagMultiline")}>^$</button>
      <button class="flag" class:on={dotAll} onclick={() => (dotAll = !dotAll)} title={t("rule.flagDotAll")}>.⏎</button>
      <span class="spacer"></span>
      {#if result?.error}
        <span class="err">{result.error}</span>
      {:else if result}
        <span class="badge" class:ok={result.matches.length > 0}>
          {tn("tester.match1", "tester.matchMany", result.matches.length)}{result.truncated ? "+" : ""}
        </span>
        <span class="faint small">{formatNumber(result.elapsedMs, 1)} ms</span>
      {/if}
    </div>
  </div>

  <div class="body">
    <div class="sample">
      <div class="label-row">
        <span class="lbl">{t("tester.sample")}</span>
        {#if session.page}
          <button class="btn ghost small" onclick={() => (text = session.page?.content ?? text)}>{t("tester.useCurrentPage")}</button>
        {/if}
      </div>
      <div class="editor mono">
        <div class="layers">
          <div class="highlight" aria-hidden="true">{#each runs as r, i (i)}{#if r.match === null}{r.text}{:else}<mark class:sel={r.match === selected} class:odd={r.match % 2 === 1}>{r.text}</mark>{/if}{/each}{"\n"}</div>
          <textarea bind:value={text} spellcheck="false" placeholder={t("tester.samplePlaceholder")}></textarea>
        </div>
      </div>
    </div>

    <div class="side">
      <div class="tabs" role="tablist">
        <button role="tab" class:active={tab === "matches"} onclick={() => (tab = "matches")}>{t("tester.matches")}</button>
        <button role="tab" class:active={tab === "replace"} onclick={() => (tab = "replace")}>{t("tester.result")}</button>
        <button role="tab" class:active={tab === "explain"} onclick={() => (tab = "explain")}>{t("tester.explanation")}</button>
      </div>
      <div class="panel-body scroll">
        {#if tab === "matches"}
          {#if result?.matches.length}
            <ol class="matches">
              {#each result.matches as m, i (i)}
                <li>
                  <button class:sel={i === selected} onclick={() => (selected = i)}>
                    <span class="faint">#{i + 1}</span> <code>{m.text || "∅"}</code>
                    <span class="faint small">{m.start}–{m.end}</span>
                  </button>
                </li>
              {/each}
            </ol>
            {#if current?.groups.length}
              <table>
                <thead><tr><th>{t("tester.group")}</th><th>{t("tester.value")}</th></tr></thead>
                <tbody>
                  {#each current.groups as g (g.index)}
                    <tr>
                      <td class="mono">{g.name ? `${g.index} ‹${g.name}›` : g.index}</td>
                      <td class="mono">{g.text ?? t("tester.noParticipation")}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            {/if}
          {:else}
            <p class="faint">{t("tester.noMatches")}</p>
          {/if}
        {:else if tab === "replace"}
          <p class="faint small">{tn("tester.replacements1", "tester.replacementsMany", result?.replacements ?? 0)}</p>
          <pre class="mono out">{result?.replaced ?? ""}</pre>
        {:else}
          {#if pieces.length}
            <ul class="explain">
              {#each pieces as p, i (i)}
                <li style="padding-left: {p.depth * 14}px">
                  <code>{p.token}</code>
                  <span>{t(p.key, p.params)}</span>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="faint">{mode === "plain" ? t("tester.plainExplain") : t("tester.emptyPattern")}</p>
          {/if}
        {/if}
      </div>
    </div>
  </div>

  <footer>
    <span class="faint small">{t("tester.engineNote")}</span>
    <span class="spacer"></span>
    <button class="btn ghost" onclick={() => dialog.close()}>{t("login.cancel")}</button>
    <button class="btn primary" onclick={apply} disabled={!pattern || !!result?.error}>
      {rule ? t("tester.applyToRule") : t("tester.createRule")}
    </button>
  </footer>
</dialog>

<style>
  dialog.tester {
    width: min(1100px, calc(100vw - 32px));
    height: min(760px, calc(100vh - 32px));
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow);
  }

  dialog[open] {
    display: flex;
    flex-direction: column;
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 35%);
  }

  header,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
  }

  header {
    border-bottom: 1px solid var(--border);
  }

  footer {
    border-top: 1px solid var(--border);
  }

  h2 {
    margin: 0;
    font-size: 15px;
    flex: 1;
  }

  .inputs {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px 12px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }

  .flags {
    grid-column: 1 / -1;
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .flag {
    min-width: 30px;
    height: 24px;
    padding: 0 6px;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: transparent;
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-faint);
    cursor: pointer;
  }

  .flag.on {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .err {
    color: var(--danger);
    font-family: var(--mono);
    font-size: 11.5px;
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .small {
    font-size: 11.5px;
  }

  .body {
    flex: 1;
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(0, 1fr);
    min-height: 0;
  }

  .sample {
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-right: 1px solid var(--border);
  }

  .label-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px 4px 16px;
  }

  .lbl {
    font-size: 11px;
    font-weight: 600;
    color: var(--text-faint);
    text-transform: uppercase;
  }

  .editor {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: auto;
    margin: 0 12px 12px 16px;
    border: 1px solid var(--border-strong);
    border-radius: var(--radius-sm);
  }

  .layers {
    position: relative;
    min-height: 100%;
  }

  .highlight,
  .editor textarea {
    margin: 0;
    padding: 8px;
    font: inherit;
    line-height: 1.55;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .highlight {
    color: transparent;
    pointer-events: none;
    min-height: 100%;
  }

  .editor textarea {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border: 0;
    border-radius: 0;
    resize: none;
    background: transparent;
    color: var(--text);
    overflow: hidden;
  }

  mark {
    color: transparent;
    background: color-mix(in srgb, var(--accent) 28%, transparent);
    border-radius: 2px;
  }

  mark.odd {
    background: color-mix(in srgb, var(--ok) 28%, transparent);
  }

  mark.sel {
    outline: 2px solid var(--accent);
  }

  .side {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .tabs {
    display: flex;
    gap: 2px;
    padding: 6px 12px 0;
    border-bottom: 1px solid var(--border);
  }

  .tabs button {
    border: 0;
    background: none;
    padding: 6px 10px 8px;
    color: var(--text-muted);
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    cursor: pointer;
  }

  .tabs button.active {
    color: var(--text);
    border-bottom-color: var(--accent);
  }

  .panel-body {
    flex: 1;
    padding: 10px 12px;
  }

  .matches {
    list-style: none;
    margin: 0 0 10px;
    padding: 0;
    max-height: 45%;
    overflow: auto;
  }

  .matches button {
    width: 100%;
    display: flex;
    gap: 6px;
    align-items: baseline;
    border: 0;
    background: none;
    text-align: left;
    padding: 3px 6px;
    border-radius: 4px;
    cursor: pointer;
  }

  .matches button.sel {
    background: var(--accent-soft);
  }

  code {
    font-family: var(--mono);
    font-size: 12px;
    background: var(--surface-2);
    padding: 0 4px;
    border-radius: 3px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 12px;
  }

  th,
  td {
    text-align: left;
    padding: 4px 6px;
    border-bottom: 1px solid var(--border);
    vertical-align: top;
  }

  .out {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.55;
  }

  .explain {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  .explain li {
    display: flex;
    gap: 8px;
    align-items: baseline;
    padding: 3px 0;
    border-bottom: 1px dashed var(--border);
  }

  .explain code {
    flex: none;
    max-width: 45%;
  }
</style>
