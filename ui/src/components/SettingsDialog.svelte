<script lang="ts">
  import { LOCALES, t, ui, type LocaleSetting, type ThemeSetting } from "../lib/i18n/index.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let dialog: HTMLDialogElement;

  $effect(() => {
    dialog.showModal();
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
</style>
