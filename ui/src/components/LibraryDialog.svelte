<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";
  import { api, errorMessage } from "../lib/api";
  import { t, tn } from "../lib/i18n/index.svelte";
  import { library } from "../lib/library.svelte";
  import { session } from "../lib/session.svelte";
  import type { ImportedSettings } from "../lib/types";

  let { onclose, initialTab = "sets" }: { onclose: () => void; initialTab?: "sets" | "snippets" } = $props();

  let dialog: HTMLDialogElement;
  let tab = $state<"sets" | "snippets">(untrack(() => initialTab));
  let filter = $state("");
  let editingTags = $state<string | null>(null);
  let tagsDraft = $state("");
  let confirmDelete = $state<string | null>(null);
  let imported = $state<ImportedSettings | null>(null);

  $effect(() => {
    dialog.showModal();
  });

  const shown = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    return library.entries.filter(
      (e) => !f || e.name.toLowerCase().includes(f) || e.tags.some((tg) => tg.toLowerCase().includes(f)),
    );
  });

  const jsonFilter = () => [{ name: t("rules.fileType"), extensions: ["json"] }];

  async function importJson() {
    const path = await open({ filters: jsonFilter(), multiple: false });
    if (typeof path !== "string") return;
    try {
      const set = await api.readRuleset(path);
      await library.add(set);
      session.notify("success", t("rules.loaded", { name: set.name || t("rules.untitledSet"), count: set.rules.length }));
    } catch (e) {
      session.notify("error", t("rules.importFailed", { error: errorMessage(e) }));
    }
  }

  async function importAwb() {
    const path = await open({ filters: [{ name: "AutoWikiBrowser", extensions: ["xml"] }], multiple: false });
    if (typeof path !== "string") return;
    try {
      imported = await api.importAwbSettings(path);
    } catch (e) {
      session.notify("error", t("rules.importFailed", { error: errorMessage(e) }));
    }
  }

  async function applyImport(withOptions: boolean) {
    const s = imported;
    if (!s) return;
    await library.add(s.rules);
    if (withOptions) {
      const k = s.skip;
      const o = session.options.skip;
      if (k.ifNoChange !== null) o.ifNoChange = k.ifNoChange;
      if (k.ifInUse !== null) o.ifInUse = k.ifInUse;
      if (k.ifWhitespaceOnly !== null) o.ifWhitespaceOnly = k.ifWhitespaceOnly;
      if (k.ifOnlyGenfixes !== null) o.ifOnlyGenfixes = k.ifOnlyGenfixes;
      if (k.ifContains !== null) o.ifContains = k.ifContains;
      if (k.ifNotContains !== null) o.ifNotContains = k.ifNotContains;
      if (k.skipRedirects !== null) session.prefs.skipRedirects = k.skipRedirects;
      if (k.skipMissing !== null) session.prefs.skipMissing = k.skipMissing;
      if (s.summary) session.prefs.summary = s.summary;
      if (s.minor !== null) session.prefs.minor = s.minor;
      if (s.genfixes !== null) session.options.genfixes.enabled = s.genfixes;
      if (s.titles.length) session.addTitles(s.titles);
    }
    session.notify("success", t("awb.imported", { count: s.rules.rules.length }));
    imported = null;
  }

  async function exportActive() {
    const name = (session.ruleset.name || t("rules.defaultFileName")).replace(/[^\p{L}\p{N}._-]+/gu, "-");
    const path = await save({ filters: jsonFilter(), defaultPath: `${name}.json` });
    if (!path) return;
    try {
      await api.writeRuleset(path, $state.snapshot(session.ruleset));
      session.notify("success", t("rules.exported", { path }));
    } catch (e) {
      session.notify("error", t("rules.exportFailed", { error: errorMessage(e) }));
    }
  }

  function startTags(file: string, tags: string[]) {
    editingTags = file;
    tagsDraft = tags.join(", ");
  }

  async function saveTags(file: string) {
    await library.setTags(
      file,
      tagsDraft
        .split(",")
        .map((x) => x.trim())
        .filter(Boolean),
    );
    editingTags = null;
  }
</script>

<dialog bind:this={dialog} {onclose}>
  <header>
    <h2>{t("library.title")}</h2>
    <div class="seg" role="tablist">
      <button role="tab" class:active={tab === "sets"} onclick={() => (tab = "sets")}>{t("library.sets")}</button>
      <button role="tab" class:active={tab === "snippets"} onclick={() => (tab = "snippets")}>
        {t("library.snippets")} <span class="faint">{library.snippets.length}</span>
      </button>
    </div>
    <span class="spacer"></span>
    <button class="btn ghost small icon" onclick={() => dialog.close()} aria-label={t("settings.close")}>✕</button>
  </header>

  {#if imported}
    <section class="import">
      <h3>{t("awb.previewTitle")}</h3>
      <ul>
        <li>{tn("awb.rules1", "awb.rulesMany", imported.rules.rules.length)}</li>
        {#if imported.summary}<li>{t("awb.summary", { summary: imported.summary })}</li>{/if}
        {#if imported.titles.length}<li>{tn("awb.titles1", "awb.titlesMany", imported.titles.length)}</li>{/if}
        {#if Object.values(imported.skip).some((v) => v !== null)}<li>{t("awb.skipOptions")}</li>{/if}
        {#if imported.advancedSkipped}<li class="warn">{tn("awb.advancedSkipped1", "awb.advancedSkippedMany", imported.advancedSkipped)}</li>{/if}
      </ul>
      <div class="row">
        <button class="btn ghost" onclick={() => (imported = null)}>{t("login.cancel")}</button>
        <span class="spacer"></span>
        <button class="btn" onclick={() => applyImport(false)}>{t("awb.rulesOnly")}</button>
        <button class="btn primary" onclick={() => applyImport(true)}>{t("awb.rulesAndOptions")}</button>
      </div>
    </section>
  {:else if tab === "sets"}
    <div class="toolbar">
      <input type="search" bind:value={filter} placeholder={t("library.filter")} />
      <button class="btn small" onclick={() => library.create()}>{t("library.new")}</button>
      <button class="btn small ghost" onclick={importJson}>{t("rules.import")}</button>
      <button class="btn small ghost" onclick={importAwb}>{t("awb.import")}</button>
      <button class="btn small ghost" onclick={exportActive}>{t("rules.export")}</button>
    </div>
    {#if !library.available}
      <p class="faint pad">{t("library.unavailable")}</p>
    {/if}
    <ul class="list scroll">
      {#each shown as e (e.file)}
        <li class:active={e.file === library.activeFile}>
          <button class="open" onclick={() => library.open(e.file)}>
            <strong>{e.name}</strong>
            <span class="faint">{tn("library.rules1", "library.rulesMany", e.count)}</span>
            {#each e.tags as tg (tg)}<span class="badge">{tg}</span>{/each}
            {#if e.file === library.activeFile}<span class="badge accent">{t("library.active")}</span>{/if}
          </button>
          {#if editingTags === e.file}
            <input
              class="tags"
              type="text"
              bind:value={tagsDraft}
              placeholder={t("library.tagsPlaceholder")}
              onkeydown={(ev) => ev.key === "Enter" && saveTags(e.file)}
            />
            <button class="btn small" onclick={() => saveTags(e.file)}>OK</button>
          {:else if confirmDelete === e.file}
            <span class="warn small">{t("library.confirmDelete")}</span>
            <button class="btn small danger" onclick={() => { confirmDelete = null; library.remove(e.file); }}>{t("rule.delete")}</button>
            <button class="btn small ghost" onclick={() => (confirmDelete = null)}>{t("login.cancel")}</button>
          {:else}
            <button class="btn ghost small" onclick={() => startTags(e.file, e.tags)}>{t("library.tags")}</button>
            <button class="btn ghost small" onclick={() => library.duplicate(e.file)}>{t("rule.duplicate")}</button>
            <button class="btn ghost small" onclick={() => (confirmDelete = e.file)}>{t("rule.delete")}</button>
          {/if}
        </li>
      {:else}
        <li class="faint pad">{t("library.empty")}</li>
      {/each}
    </ul>
  {:else}
    <p class="faint pad">{t("snippets.help")}</p>
    <ul class="list scroll">
      {#each library.snippets as s (s.id)}
        <li>
          <div class="open static">
            <strong>{s.name || t("snippets.unnamed")}</strong>
            <code>{s.find}</code>
            <span class="faint">→</span>
            <code>{s.replace || "∅"}</code>
          </div>
          <button class="btn small" onclick={() => { library.insertSnippet(s); session.notify("info", t("snippets.inserted", { name: s.name || s.find })); }}>
            {t("snippets.insert")}
          </button>
          <button class="btn ghost small" onclick={() => library.removeSnippet(s.id)}>{t("rule.delete")}</button>
        </li>
      {:else}
        <li class="faint pad">{t("snippets.empty")}</li>
      {/each}
    </ul>
  {/if}
</dialog>

<style>
  dialog {
    width: min(760px, calc(100vw - 32px));
    height: min(560px, calc(100vh - 32px));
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

  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--border);
  }

  h2 {
    margin: 0;
    font-size: 15px;
  }

  h3 {
    margin: 0 0 8px;
    font-size: 14px;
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
    padding: 3px 10px;
    border-radius: 4px;
    cursor: pointer;
    color: var(--text-muted);
  }

  .seg button.active {
    background: var(--surface);
    color: var(--text);
  }

  .toolbar {
    display: flex;
    gap: 6px;
    padding: 10px 16px;
    border-bottom: 1px solid var(--border);
  }

  .toolbar input {
    flex: 1;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 6px 10px 12px;
    flex: 1;
  }

  .list li {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 2px 0;
  }

  .list li.active .open {
    background: var(--accent-soft);
  }

  .open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
    cursor: pointer;
    overflow: hidden;
  }

  .open:hover {
    background: var(--surface-2);
  }

  .open.static {
    cursor: default;
  }

  .open strong {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  code {
    font-family: var(--mono);
    font-size: 11.5px;
    background: var(--surface-2);
    padding: 0 4px;
    border-radius: 3px;
    max-width: 30%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .tags {
    width: 200px;
  }

  .pad {
    padding: 10px 16px;
    margin: 0;
  }

  .small {
    font-size: 12px;
  }

  .warn {
    color: var(--warn);
  }

  .btn.danger {
    background: var(--danger);
    border-color: var(--danger);
    color: var(--surface);
  }

  .import {
    padding: 14px 16px;
  }

  .import ul {
    margin: 0 0 12px;
    padding-left: 20px;
  }

  .row {
    display: flex;
    gap: 6px;
  }
</style>
