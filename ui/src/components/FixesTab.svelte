<script lang="ts">
  import { api } from "../lib/api";
  import { t, type MessageKey } from "../lib/i18n/index.svelte";
  import { session } from "../lib/session.svelte";
  import type { FixInfo } from "../lib/types";

  let fixes = $state<FixInfo[]>([]);

  $effect(() => {
    api
      .genfixList()
      .then((list) => (fixes = list))
      .catch(() => (fixes = []));
  });

  const lang = $derived((session.site?.lang ?? "").split("-")[0] ?? "");
  const hitsById = $derived(new Map((session.result?.fixHits ?? []).map((h) => [h.id, h.count])));

  function isOn(f: FixInfo): boolean {
    return session.options.genfixes.fixes[f.id] ?? f.defaultOn;
  }

  function appliesHere(f: FixInfo): boolean {
    return !f.langs.length || !lang || f.langs.includes(lang);
  }

  function toggle(f: FixInfo, on: boolean) {
    session.options.genfixes.fixes = { ...session.options.genfixes.fixes, [f.id]: on };
  }
</script>

<div class="fixes scroll">
  <label class="check master">
    <input type="checkbox" bind:checked={session.options.genfixes.enabled} />
    <strong>{t("fixes.enable")}</strong>
  </label>
  <p class="faint hint">{t("fixes.help")}</p>
  <label class="check">
    <input type="checkbox" bind:checked={session.options.skip.ifOnlyGenfixes} />
    {t("options.skipOnlyGenfixes")}
  </label>

  <ul class:disabled={!session.options.genfixes.enabled}>
    {#each fixes as f (f.id)}
      <li class:na={!appliesHere(f)}>
        <label class="check">
          <input type="checkbox" checked={isOn(f)} onchange={(e) => toggle(f, e.currentTarget.checked)} disabled={!session.options.genfixes.enabled} />
          <span class="name">{t(`fix.${f.id}.name` as MessageKey)}</span>
          {#if f.langs.length}<span class="badge" title={t("fixes.onlyOn", { langs: f.langs.join(", ") })}>{f.langs.join(", ")}</span>{/if}
          {#if hitsById.get(f.id)}<span class="badge ok">{hitsById.get(f.id)}</span>{/if}
        </label>
        <p class="desc faint">{t(`fix.${f.id}.desc` as MessageKey)}</p>
      </li>
    {/each}
  </ul>
  <p class="faint hint">{t("fixes.credit")}</p>
</div>

<style>
  .fixes {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px 14px;
  }

  .master {
    font-size: 13px;
  }

  .hint {
    margin: 0;
    font-size: 11.5px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  ul.disabled {
    opacity: 0.5;
  }

  li {
    padding: 6px 8px;
    border: 1px solid var(--border);
    border-radius: var(--radius-sm);
  }

  li.na {
    opacity: 0.55;
  }

  .name {
    font-weight: 600;
  }

  .desc {
    margin: 2px 0 0 22px;
    font-size: 11.5px;
  }
</style>
