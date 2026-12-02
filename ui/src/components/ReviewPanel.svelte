<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import DiffView from "./DiffView.svelte";
  import { save } from "@tauri-apps/plugin-dialog";
  import { api, errorMessage } from "../lib/api";
  import { describeSkip, session, type RunMode } from "../lib/session.svelte";
  import { formatNumber, t, tn, ui, type MessageKey } from "../lib/i18n/index.svelte";
  import { reportCsv, reportHtml } from "../lib/report";

  const modes: RunMode[] = ["review", "dryRun", "bot"];

  async function exportReport(kind: "html" | "csv") {
    const path = await save({
      filters: [{ name: kind.toUpperCase(), extensions: [kind] }],
      defaultPath: `awb-rs-${t("report.fileName")}.${kind}`,
    });
    if (!path) return;
    const labels = {
      title: t("report.title"),
      generated: t("report.generated"),
      page: t("report.page"),
      outcome: t("report.outcome"),
      detail: t("report.detail"),
      summary: t("review.summaryPlaceholder"),
      change: t("report.change"),
      skip: t("report.skip"),
      error: t("report.error"),
      totals: t("report.totals"),
    };
    const entries = $state.snapshot(session.report);
    const body =
      kind === "html"
        ? reportHtml(entries, { wiki: session.site?.siteName ?? session.wiki, ruleset: session.ruleset.name, lang: ui.locale }, labels)
        : reportCsv(entries);
    try {
      await api.writeTextFile(path, body);
      session.notify("success", t("report.saved", { path }));
    } catch (e) {
      session.notify("error", errorMessage(e));
    }
  }

  const reportCounts = $derived({
    change: session.report.filter((r) => r.outcome === "change").length,
    skip: session.report.filter((r) => r.outcome === "skip").length,
    error: session.report.filter((r) => r.outcome === "error").length,
  });

  let tab = $state<"diff" | "edit" | "original">("diff");
  let editTimer: ReturnType<typeof setTimeout> | undefined;

  const isMac = navigator.platform.toLowerCase().includes("mac");
  const mod = isMac ? "⌘" : "Ctrl+";

  const stats = $derived(session.displayedDiff?.stats);
  const hits = $derived(session.result?.hits.filter((h) => h.replacements > 0 || h.error) ?? []);

  function pageUrl(title: string): string | null {
    const base = session.site?.mainPageUrl;
    if (!base) return null;
    const encoded = encodeURIComponent(title.replace(/ /g, "_")).replace(/%3A/g, ":").replace(/%2F/g, "/");
    return base.replace(/\/[^/]*$/, "/" + encoded);
  }

  function onEdit(e: Event) {
    const text = (e.currentTarget as HTMLTextAreaElement).value;
    // Update the text right away (so re-renders never clobber typing);
    // only the diff computation is debounced.
    session.editedText = text;
    clearTimeout(editTimer);
    editTimer = setTimeout(() => session.setEditedText(text), 200);
  }

  function signed(n: number) {
    return n > 0 ? `+${formatNumber(n)}` : formatNumber(n);
  }
</script>

<section class="panel review">
  <div class="panel-header">
    {#if session.page}
      {@const url = pageUrl(session.page.title)}
      <h2 class="page-title" title={session.page.title}>{session.page.title}</h2>
      {#if url}
        <button class="btn ghost small icon" onclick={() => openUrl(url)} title={t("review.openOnWiki")} aria-label={t("review.openOnWiki")}>↗</button>
      {/if}
      {#if !session.page.exists}<span class="badge warn">{t("review.newPage")}</span>{/if}
      {#if stats}
        <span class="badge ok">+{stats.linesAdded}</span>
        <span class="badge danger">−{stats.linesRemoved}</span>
        <span class="badge" title={t("review.bytesTitle")}>{signed(stats.bytesDelta)} B</span>
      {/if}
    {:else}
      <span class="panel-title">{t("review.title")}</span>
    {/if}
    <div class="spacer"></div>
    <div class="seg modes" role="radiogroup" aria-label={t("mode.label")}>
      {#each modes as m (m)}
        <button
          role="radio"
          aria-checked={session.mode === m}
          class:active={session.mode === m}
          class:bot={m === "bot"}
          disabled={(m === "bot" && !session.botAllowed) || session.running}
          title={m === "bot" && !session.botAllowed ? t("mode.botUnavailable") : t(`mode.${m}.title` as MessageKey)}
          onclick={() => session.setMode(m)}>{t(`mode.${m}` as MessageKey)}</button
        >
      {/each}
    </div>
    {#if session.running && session.mode === "bot"}
      <button class="btn stop" onclick={() => session.stop()} title="{mod}Enter">■ {t("mode.stop")}</button>
    {:else if session.running}
      <button class="btn small" onclick={() => session.stop()} title="{mod}Enter">{t("review.pause")}</button>
    {:else}
      <button class="btn small primary" onclick={() => session.start()} disabled={!session.counts.pending || !session.site} title="{mod}Enter">
        {t("review.start")} <kbd>{mod}↵</kbd>
      </button>
    {/if}
  </div>

  {#if session.stopNotice}
    <div class="banner danger">
      ⚠ {session.stopNotice}
      <button class="btn small ghost" onclick={() => (session.stopNotice = null)}>{t("settings.close")}</button>
    </div>
  {/if}
  {#if session.mode === "bot" && session.running}
    <div class="banner botbar">{t("mode.botRunning", { rate: formatNumber(session.automation.editsPerMinute, 1) })}</div>
  {/if}

  {#if session.page && session.result}
    <div class="tabs" role="tablist">
      <button role="tab" class:active={tab === "diff"} aria-selected={tab === "diff"} onclick={() => (tab = "diff")}>{t("review.tabChanges")}</button>
      <button role="tab" class:active={tab === "edit"} aria-selected={tab === "edit"} onclick={() => (tab = "edit")}>
        {t("review.tabEdit")}{#if session.editedText !== null}<span class="dot" title={t("review.handEdited")}></span>{/if}
      </button>
      <button role="tab" class:active={tab === "original"} aria-selected={tab === "original"} onclick={() => (tab = "original")}>{t("review.tabOriginal")}</button>
      <div class="spacer"></div>
      <button
        class="btn ghost small"
        onclick={() => ui.setDiffView(ui.diffView === "split" ? "unified" : "split")}
        title={t("diff.toggleTitle")}>{ui.diffView === "split" ? t("diff.unified") : t("diff.split")}</button
      >
      {#if session.result.protectedRegions > 0}
        <span class="faint small" title={t("review.protectedTitle")}>
          {tn("review.protected1", "review.protectedMany", session.result.protectedRegions)}
        </span>
      {/if}
    </div>

    {#if session.result.skip}
      <div class="banner warn">
        {t("review.wouldSkip")} <strong>{describeSkip(session.result.skip)}</strong>
      </div>
    {/if}
    {#if session.editedText !== null}
      <div class="banner info">
        {t("review.manualEdits")}
        <button class="btn small ghost" onclick={() => session.discardManualEdits()}>{t("review.discard")}</button>
      </div>
    {/if}

    <div class="body scroll">
      {#if tab === "diff"}
        {#if session.displayedDiff && session.displayedDiff.hunks.length}
          <DiffView diff={session.displayedDiff} view={ui.diffView} />
        {:else}
          <div class="empty faint">{t("review.noChanges")}</div>
        {/if}
      {:else if tab === "edit"}
        <textarea class="mono editor" value={session.currentText} oninput={onEdit} spellcheck="false"></textarea>
      {:else}
        <pre class="mono original">{session.page.content}</pre>
      {/if}
    </div>

    {#if hits.length || session.result.fixHits.length || session.result.pluginHits.length}
      <div class="hits">
        {#each hits as hit (hit.ruleId)}
          <span class="badge" class:danger={!!hit.error} title={hit.error ?? t("review.replacements", { count: formatNumber(hit.replacements) })}>
            {hit.label}{#if !hit.error}&nbsp;<span class="faint">×{hit.replacements}</span>{/if}
          </span>
        {/each}
        {#each session.result.fixHits as f (f.id)}
          <span class="badge accent" title={t("fixes.tab")}>{t(`fix.${f.id}.name` as MessageKey)}&nbsp;<span class="faint">×{f.count}</span></span>
        {/each}
        {#each session.result.pluginHits as p (p)}
          <span class="badge accent" title={t("lua.tab")}>{p}.lua</span>
        {/each}
      </div>
    {/if}
    {#if session.result.notices.length}
      <ul class="notices">
        {#each session.result.notices as n, i (i)}
          <li>⚑ {t(`notice.${n.code}` as MessageKey, { detail: n.detail })}</li>
        {/each}
      </ul>
    {/if}

    <footer>
      <input
        class="summary"
        type="text"
        bind:value={session.prefs.summary}
        placeholder={t("review.summaryPlaceholder")}
        aria-label={t("review.summaryPlaceholder")}
      />
      <div class="summary-preview faint" title={session.fullSummary}>
        {session.fullSummary || t("review.noSummary")}
      </div>
      <div class="actions">
        <label class="check"><input type="checkbox" bind:checked={session.prefs.appendAutoSummary} /> {t("review.autoSummary")}</label>
        <label class="check"><input type="checkbox" bind:checked={session.prefs.minor} /> {t("review.minor")}</label>
        {#if session.access?.botMode}
          <label class="check"><input type="checkbox" bind:checked={session.prefs.markBot} /> {t("review.bot")}</label>
        {/if}
        <div class="spacer"></div>
        <button class="btn" onclick={() => session.skip()} disabled={session.busy !== null}>{t("review.skip")} <kbd>{mod}D</kbd></button>
        <button class="btn primary" onclick={() => session.save()} disabled={!session.canSave} title={session.user ? "" : t("review.loginToSave")}>
          {session.busy === "saving" ? t("review.saving") : t("review.save")} <kbd>{mod}S</kbd>
        </button>
      </div>
    </footer>
  {:else}
    <div class="placeholder">
      {#if session.busy === "loading"}
        <p class="muted">{t("review.loading")}</p>
      {:else if session.mode === "dryRun" && session.report.length}
        <div class="report">
          <h3>{session.running ? t("report.running") : t("report.title")}</h3>
          <p>
            <span class="badge ok">{t("report.change")}: {reportCounts.change}</span>
            <span class="badge">{t("report.skip")}: {reportCounts.skip}</span>
            {#if reportCounts.error}<span class="badge danger">{t("report.error")}: {reportCounts.error}</span>{/if}
          </p>
          <p class="muted">{t("report.help")}</p>
          <div class="row">
            <button class="btn primary" onclick={() => exportReport("html")} disabled={session.running}>{t("report.exportHtml")}</button>
            <button class="btn" onclick={() => exportReport("csv")} disabled={session.running}>{t("report.exportCsv")}</button>
          </div>
        </div>
      {:else}
        <div class="steps">
          <p class:done={!!session.site}><span>1</span> {t("steps.connect")}</p>
          <p class:done={!!session.user}><span>2</span> {t("steps.login")}</p>
          <p class:done={session.counts.total > 0}><span>3</span> {t("steps.list")}</p>
          <p><span>4</span> <span class="text">{@html t("steps.startHtml")}</span></p>
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .modes {
    margin-right: 4px;
  }

  .seg {
    display: inline-flex;
    padding: 2px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
  }

  .seg button {
    border: 0;
    background: transparent;
    padding: 2px 8px;
    border-radius: 4px;
    cursor: pointer;
    font-size: 12px;
    color: var(--text-muted);
  }

  .seg button.active {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 1px 2px rgb(0 0 0 / 10%);
  }

  .seg button.bot.active {
    color: var(--danger);
  }

  .seg button:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .btn.stop {
    background: var(--danger);
    border-color: var(--danger);
    color: var(--surface);
    font-weight: 700;
    height: 30px;
    padding: 0 16px;
  }

  .banner.danger {
    background: var(--danger-soft);
    color: var(--danger);
  }

  .banner.botbar {
    background: var(--danger-soft);
    color: var(--danger);
    font-weight: 600;
  }

  .notices {
    list-style: none;
    margin: 0;
    padding: 6px 12px;
    border-top: 1px solid var(--border);
    font-size: 12px;
    color: var(--warn);
    max-height: 90px;
    overflow: auto;
  }

  .report {
    text-align: center;
    max-width: 420px;
  }

  .report h3 {
    margin: 0 0 10px;
  }

  .report .row {
    display: flex;
    justify-content: center;
    gap: 8px;
  }

  .page-title {
    margin: 0;
    font-size: 15px;
    font-weight: 650;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tabs {
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 6px 10px 0;
    border-bottom: 1px solid var(--border);
  }

  .tabs button {
    position: relative;
    border: 0;
    background: none;
    padding: 6px 10px 8px;
    color: var(--text-muted);
    cursor: pointer;
    border-bottom: 2px solid transparent;
    margin-bottom: -1px;
    font-weight: 500;
  }

  .tabs button.active {
    color: var(--text);
    border-bottom-color: var(--accent);
  }

  .dot {
    display: inline-block;
    width: 6px;
    height: 6px;
    margin-left: 5px;
    border-radius: 50%;
    background: var(--warn);
    vertical-align: middle;
  }

  .small {
    font-size: 11.5px;
    padding-bottom: 6px;
  }

  .banner {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    font-size: 12px;
    border-bottom: 1px solid var(--border);
  }

  .banner.warn {
    background: var(--warn-soft);
    color: var(--warn);
  }

  .banner.info {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .body {
    flex: 1;
    display: flex;
    flex-direction: column;
  }

  .editor {
    flex: 1;
    border: 0;
    border-radius: 0;
    resize: none;
    padding: 10px 12px;
    line-height: 1.55;
  }

  .original {
    margin: 0;
    padding: 10px 12px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    line-height: 1.55;
  }

  .empty {
    padding: 40px;
    text-align: center;
  }

  .hits {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    padding: 8px 12px;
    border-top: 1px solid var(--border);
  }

  footer {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 12px;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
  }

  .summary-preview {
    font-size: 11.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .actions .btn {
    margin-left: -6px;
  }

  .placeholder {
    flex: 1;
    display: grid;
    place-items: center;
  }

  .steps p {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 10px 0;
    color: var(--text-muted);
  }

  .steps span:not(.text) {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid var(--border-strong);
    font-size: 11px;
    font-weight: 700;
  }

  .steps p.done {
    color: var(--text-faint);
    text-decoration: line-through;
  }

  .steps p.done span:not(.text) {
    background: var(--ok);
    border-color: var(--ok);
    color: var(--surface);
  }
</style>
