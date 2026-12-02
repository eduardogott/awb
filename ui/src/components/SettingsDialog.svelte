<script lang="ts">
  import { api } from "../lib/api";
  import { LOCALES, t, ui, type LocaleSetting, type ThemeSetting } from "../lib/i18n/index.svelte";
  import { updater } from "../lib/updater.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let dialog: HTMLDialogElement;

  let dataDir = $state<string | null>(null);

  $effect(() => {
    dialog.showModal();
    api
      .storeLocation()
      .then((d) => (dataDir = d))
      .catch(() => (dataDir = null));
  });
</script>

<dialog bind:this={dialog} onclose={onclose} onclick={(e) => e.target === dialog && dialog.close()}>
  <form method="dialog">
    <header>
      <h2>{t("settings.title")}</h2>
      <button class="btn ghost small icon" aria-label={t("settings.close")} title={t("settings.close")}>✕</button>
    </header>

    <label class="field">
      <span>{t("settings.language")}</span>
      <select value={ui.language} onchange={(e) => ui.setLanguage(e.currentTarget.value as LocaleSetting)}>
        <option value="auto">{t("settings.languageAuto")}</option>
        {#each LOCALES as l (l.id)}
          <option value={l.id}>{l.name}</option>
        {/each}
      </select>
    </label>

    <label class="field">
      <span>{t("settings.theme")}</span>
      <select value={ui.theme} onchange={(e) => ui.setTheme(e.currentTarget.value as ThemeSetting)}>
        <option value="auto">{t("settings.themeAuto")}</option>
        <option value="light">{t("settings.themeLight")}</option>
        <option value="dark">{t("settings.themeDark")}</option>
      </select>
    </label>

    <label class="field">
      <span>{t("settings.diffView")}</span>
      <select value={ui.diffView} onchange={(e) => ui.setDiffView(e.currentTarget.value as "unified" | "split")}>
        <option value="unified">{t("diff.unified")}</option>
        <option value="split">{t("diff.split")}</option>
      </select>
    </label>

    <div class="field">
      <span>{t("update.title")}</span>
      <label class="check"><input type="checkbox" checked={ui.autoUpdate} onchange={(e) => ui.setAutoUpdate(e.currentTarget.checked)} /> {t("update.auto")}</label>
      <div class="row">
        <button type="button" class="btn small" onclick={() => updater.check(false)} disabled={updater.status === "checking"}>
          {updater.status === "checking" ? t("update.checking") : t("update.checkNow")}
        </button>
        <span class="faint small">
          {#if updater.status === "none"}{t("update.upToDate")}{:else if updater.status === "available"}{t("update.available", { version: updater.version ?? "", current: __APP_VERSION__ })}{:else if updater.status === "error"}{t("update.failed", { error: updater.error ?? "" })}{/if}
        </span>
      </div>
    </div>

    {#if dataDir}
      <div class="field">
        <span>{t("settings.dataFolder")}</span>
        <code class="mono small">{dataDir}</code>
      </div>
    {/if}

    <footer>
      <span class="faint mono">{t("settings.version", { version: __APP_VERSION__ })}</span>
      <button class="btn primary">{t("settings.close")}</button>
    </footer>
  </form>
</dialog>

<style>
  dialog {
    width: min(400px, calc(100vw - 32px));
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 35%);
  }

  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px;
  }

  header,
  footer {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  h2 {
    margin: 0;
    font-size: 15px;
  }

  footer {
    margin-top: 4px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .small {
    font-size: 11.5px;
  }

  code {
    overflow-wrap: anywhere;
    background: var(--surface-2);
    padding: 4px 6px;
    border-radius: 4px;
  }
</style>
