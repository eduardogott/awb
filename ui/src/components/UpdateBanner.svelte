<script lang="ts">
  import { formatNumber, t } from "../lib/i18n/index.svelte";
  import { updater } from "../lib/updater.svelte";
</script>

{#if !updater.dismissed && (updater.status === "available" || updater.status === "downloading" || (updater.status === "error" && updater.version))}
  <div class="update" role="status">
    {#if updater.status === "downloading"}
      <span>{t("update.downloading", { version: updater.version ?? "" })}</span>
      <progress value={updater.progress} max="1"></progress>
      <span class="faint">{formatNumber(Math.round(updater.progress * 100))}%</span>
    {:else if updater.status === "error"}
      <span>{t("update.failed", { error: updater.error ?? "" })}</span>
      <button class="btn small ghost" onclick={() => (updater.dismissed = true)}>{t("settings.close")}</button>
    {:else}
      <span>{t("update.available", { version: updater.version ?? "", current: __APP_VERSION__ })}</span>
      {#if updater.notes}
        <details>
          <summary>{t("update.notes")}</summary>
          <pre>{updater.notes}</pre>
        </details>
      {/if}
      <span class="spacer"></span>
      <button class="btn small ghost" onclick={() => (updater.dismissed = true)}>{t("update.later")}</button>
      <button class="btn small primary" onclick={() => updater.install()}>{t("update.install")}</button>
    {/if}
  </div>
{/if}

<style>
  .update {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 14px;
    background: var(--accent-soft);
    color: var(--accent);
    border-bottom: 1px solid var(--border);
    font-size: 12.5px;
  }

  details {
    position: relative;
  }

  pre {
    position: absolute;
    z-index: 20;
    top: 100%;
    left: 0;
    width: min(520px, 80vw);
    max-height: 300px;
    overflow: auto;
    padding: 10px;
    white-space: pre-wrap;
    background: var(--surface);
    color: var(--text);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    box-shadow: var(--shadow);
  }

  progress {
    width: 160px;
  }
</style>
