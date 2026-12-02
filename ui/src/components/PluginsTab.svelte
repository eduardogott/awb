<script lang="ts">
  import { errorMessage } from "../lib/api";
  import { t } from "../lib/i18n/index.svelte";
  import { plugins } from "../lib/plugins.svelte";
  import { session } from "../lib/session.svelte";

  let openName = $state<string | null>(null);
  let confirmDelete = $state<string | null>(null);

  const errors = $derived(
    (session.result?.notices ?? []).filter((n) => n.code === "pluginError").map((n) => n.detail),
  );

  async function create() {
    try {
      openName = await plugins.create(t("lua.newName"));
    } catch (e) {
      session.notify("error", errorMessage(e));
    }
  }
</script>

<div class="plugins scroll">
  <p class="faint hint">{t("lua.help")}</p>
  {#if !plugins.available}
    <p class="faint hint">{t("library.unavailable")}</p>
  {/if}

  {#each plugins.list as p (p.name)}
    <article class:open={openName === p.name}>
      <div class="head">
        <input type="checkbox" checked={p.enabled} onchange={(e) => plugins.setEnabled(p.name, e.currentTarget.checked)} title={t("lua.enable")} />
        <button class="name" onclick={() => (openName = openName === p.name ? null : p.name)}>
          {openName === p.name ? "▾" : "▸"} {p.name}.lua
        </button>
        {#if session.result?.pluginHits.includes(p.name)}<span class="badge ok">{t("lua.changed")}</span>{/if}
        {#if confirmDelete === p.name}
          <button class="btn small" onclick={() => { confirmDelete = null; plugins.remove(p.name); }}>{t("rule.delete")}</button>
          <button class="btn small ghost" onclick={() => (confirmDelete = null)}>{t("login.cancel")}</button>
        {:else}
          <button class="btn ghost small icon" onclick={() => (confirmDelete = p.name)} aria-label={t("rule.delete")}>✕</button>
        {/if}
      </div>
      {#if openName === p.name}
        <textarea class="mono code" spellcheck="false" value={p.code} oninput={(e) => plugins.updateCode(p.name, e.currentTarget.value)}></textarea>
      {/if}
    </article>
  {:else}
    <p class="faint empty">{t("lua.none")}</p>
  {/each}

  <button class="btn add" onclick={create} disabled={!plugins.available}>{t("lua.add")}</button>

  {#if errors.length}
    <div class="errors">
      {#each errors as e (e)}<p class="mono">{e}</p>{/each}
    </div>
  {/if}
  {#if session.result?.pluginLog.length}
    <details>
      <summary>{t("lua.log")} ({session.result.pluginLog.length})</summary>
      <pre class="mono">{session.result.pluginLog.join("\n")}</pre>
    </details>
  {/if}
</div>

<style>
  .plugins {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px 14px;
  }

  .hint {
    margin: 0;
    font-size: 11.5px;
  }

  article {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: 6px 8px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .head input {
    accent-color: var(--accent);
  }

  .name {
    flex: 1;
    text-align: left;
    border: 0;
    background: none;
    font-family: var(--mono);
    font-size: 12px;
    cursor: pointer;
  }

  .code {
    width: 100%;
    min-height: 260px;
    margin-top: 6px;
    line-height: 1.5;
    tab-size: 2;
  }

  .add {
    border-style: dashed;
  }

  .empty {
    text-align: center;
    margin: 12px 0 4px;
  }

  .errors p {
    margin: 0 0 4px;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 11.5px;
  }

  pre {
    margin: 4px 0 0;
    white-space: pre-wrap;
    font-size: 11.5px;
  }
</style>
