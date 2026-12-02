<script lang="ts">
  import { session } from "../lib/session.svelte";
  import { formatNumber, t, ui } from "../lib/i18n/index.svelte";

  let showLog = $state(false);
  const last = $derived(session.log.at(-1));
</script>

<footer>
  <span><strong>{formatNumber(session.counts.pending)}</strong> <span class="muted">{t("status.todo")}</span></span>
  <span class="ok"><strong>{formatNumber(session.counts.saved)}</strong> <span class="muted">{t("status.saved")}</span></span>
  <span><strong>{formatNumber(session.counts.skipped)}</strong> <span class="muted">{t("status.skipped")}</span></span>
  {#if session.counts.error}
    <span class="danger"><strong>{formatNumber(session.counts.error)}</strong> <span class="muted">{t("status.failed")}</span></span>
  {/if}
  {#if session.counts.checked}
    <span><strong>{formatNumber(session.counts.checked)}</strong> <span class="muted">{t("status.checked")}</span></span>
  {/if}
  {#if session.editRate > 0}
    <span class="muted">{t("status.rate", { rate: formatNumber(session.editRate, 1) })}</span>
  {/if}
  <div class="spacer"></div>
  {#if session.lastSave}
    <button class="btn ghost small" onclick={() => session.undoLast()} disabled={session.busy !== null} title={t("undo.title", { title: session.lastSave.title })}>
      ↶ {t("undo.action")}
    </button>
  {/if}
  {#if last}
    <button class="last {last.level}" onclick={() => (showLog = !showLog)} title={t("status.showLog")}>
      {last.text}
    </button>
  {/if}

  {#if showLog}
    <div class="log mono">
      {#each [...session.log].reverse() as entry, i (i)}
        <div class={entry.level}>
          <span class="faint">{entry.time.toLocaleTimeString(ui.locale === "pt" ? "pt-BR" : "en-US")}</span>
          {entry.text}
        </div>
      {/each}
    </div>
  {/if}
</footer>

<style>
  footer {
    position: relative;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 4px 14px;
    font-size: 12px;
    border-top: 1px solid var(--border);
    background: var(--surface);
  }

  .last {
    max-width: 50%;
    border: 0;
    background: none;
    padding: 0;
    cursor: pointer;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--text-muted);
  }

  .ok strong,
  .success {
    color: var(--ok);
  }

  .danger strong,
  .error {
    color: var(--danger);
  }

  .warn {
    color: var(--warn);
  }

  .log {
    position: absolute;
    right: 10px;
    bottom: calc(100% + 6px);
    width: min(560px, 90vw);
    max-height: 300px;
    overflow: auto;
    padding: 8px 10px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow);
    z-index: 10;
  }

  .log div {
    padding: 2px 0;
  }
</style>
