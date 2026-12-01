<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import DiffView from "./DiffView.svelte";
  import { describeSkip, session } from "../lib/session.svelte";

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
    return n > 0 ? `+${n.toLocaleString()}` : n.toLocaleString();
  }
</script>

<section class="panel review">
  <div class="panel-header">
    {#if session.page}
      {@const url = pageUrl(session.page.title)}
      <h2 class="page-title" title={session.page.title}>{session.page.title}</h2>
      {#if url}
        <button class="btn ghost small icon" onclick={() => openUrl(url)} title="Open on wiki" aria-label="Open on wiki">↗</button>
      {/if}
      {#if !session.page.exists}<span class="badge warn">new page</span>{/if}
      {#if stats}
        <span class="badge ok">+{stats.linesAdded}</span>
        <span class="badge danger">−{stats.linesRemoved}</span>
        <span class="badge" title="Size change in bytes">{signed(stats.bytesDelta)} B</span>
      {/if}
    {:else}
      <span class="panel-title">Review</span>
    {/if}
    <div class="spacer"></div>
    {#if session.running}
      <button class="btn small" onclick={() => session.stop()} title="{mod}Enter">Pause</button>
    {:else}
      <button class="btn small primary" onclick={() => session.start()} disabled={!session.counts.pending || !session.site} title="{mod}Enter">
        Start <kbd>{mod}↵</kbd>
      </button>
    {/if}
  </div>

  {#if session.page && session.result}
    <div class="tabs" role="tablist">
      <button role="tab" class:active={tab === "diff"} aria-selected={tab === "diff"} onclick={() => (tab = "diff")}>Changes</button>
      <button role="tab" class:active={tab === "edit"} aria-selected={tab === "edit"} onclick={() => (tab = "edit")}>
        Edit text{#if session.editedText !== null}<span class="dot" title="Hand-edited"></span>{/if}
      </button>
      <button role="tab" class:active={tab === "original"} aria-selected={tab === "original"} onclick={() => (tab = "original")}>Original</button>
      <div class="spacer"></div>
      {#if session.result.protectedRegions > 0}
        <span class="faint small" title="Comments, nowiki, code and math blocks are shielded from rules">
          {session.result.protectedRegions} protected region{session.result.protectedRegions === 1 ? "" : "s"}
        </span>
      {/if}
    </div>

    {#if session.result.skip}
      <div class="banner warn">
        Would be skipped: <strong>{describeSkip(session.result.skip)}</strong>
      </div>
    {/if}
    {#if session.editedText !== null}
      <div class="banner info">
        You edited this text by hand, so live rule previews are paused for this page.
        <button class="btn small ghost" onclick={() => session.discardManualEdits()}>Discard edits</button>
      </div>
    {/if}

    <div class="body scroll">
      {#if tab === "diff"}
        {#if session.displayedDiff && session.displayedDiff.hunks.length}
          <DiffView diff={session.displayedDiff} />
        {:else}
          <div class="empty faint">No changes.</div>
        {/if}
      {:else if tab === "edit"}
        <textarea class="mono editor" value={session.currentText} oninput={onEdit} spellcheck="false"></textarea>
      {:else}
        <pre class="mono original">{session.page.content}</pre>
      {/if}
    </div>

    {#if hits.length}
      <div class="hits">
        {#each hits as hit (hit.ruleId)}
          <span class="badge" class:danger={!!hit.error} title={hit.error ?? `${hit.replacements} replacement(s)`}>
            {hit.label}{#if !hit.error}&nbsp;<span class="faint">×{hit.replacements}</span>{/if}
          </span>
        {/each}
      </div>
    {/if}

    <footer>
      <input
        class="summary"
        type="text"
        bind:value={session.prefs.summary}
        placeholder="Edit summary"
        aria-label="Edit summary"
      />
      <div class="summary-preview faint" title={session.fullSummary}>
        {session.fullSummary || "(no summary)"}
      </div>
      <div class="actions">
        <label class="check"><input type="checkbox" bind:checked={session.prefs.appendAutoSummary} /> Auto summary</label>
        <label class="check"><input type="checkbox" bind:checked={session.prefs.minor} /> Minor</label>
        {#if session.user?.rights.includes("bot")}
          <label class="check"><input type="checkbox" bind:checked={session.prefs.markBot} /> Bot</label>
        {/if}
        <div class="spacer"></div>
        <button class="btn" onclick={() => session.skip()} disabled={session.busy !== null}>Skip <kbd>{mod}D</kbd></button>
        <button class="btn primary" onclick={() => session.save()} disabled={!session.canSave} title={session.user ? "" : "Log in to save"}>
          {session.busy === "saving" ? "Saving…" : "Save"} <kbd>{mod}S</kbd>
        </button>
      </div>
    </footer>
  {:else}
    <div class="placeholder">
      {#if session.busy === "loading"}
        <p class="muted">Loading page…</p>
      {:else}
        <div class="steps">
          <p class:done={!!session.site}><span>1</span> Connect to a wiki</p>
          <p class:done={!!session.user}><span>2</span> Log in with a bot password</p>
          <p class:done={session.counts.total > 0}><span>3</span> Build or paste a page list</p>
          <p><span>4</span> Press <strong>Start</strong> and review each diff — rules update the preview live</p>
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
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

  .steps span {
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

  .steps p.done span {
    background: var(--ok);
    border-color: var(--ok);
    color: var(--surface);
  }
</style>
