<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { session, type ItemStatus } from "../lib/session.svelte";
  import { formatNumber, t, tn, type MessageKey } from "../lib/i18n/index.svelte";
  import type { PageListSource } from "../lib/types";

  type Kind = PageListSource["kind"];

  const sources: Exclude<Kind, "manual">[] = [
    "category",
    "search",
    "whatLinksHere",
    "transclusions",
    "linksOn",
    "prefix",
    "userContributions",
  ];

  let kind = $state<Exclude<Kind, "manual">>("category");
  let query = $state("");
  let depth = $state(0);
  let limit = $state(500);
  let replace = $state(false);
  let filter = $state("");
  let pasting = $state(false);
  let pasted = $state("");


  const visible = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    return session.items
      .map((item, index) => ({ item, index }))
      .filter(({ item }) => !f || item.title.toLowerCase().includes(f));
  });

  function source(): PageListSource {
    const q = query.trim();
    switch (kind) {
      case "category":
        return { kind, name: q, depth };
      case "search":
        return { kind, query: q, namespaces: [] };
      case "prefix":
        return { kind, prefix: q, namespace: 0 };
      case "linksOn":
      case "whatLinksHere":
        return { kind, title: q };
      case "transclusions":
        return { kind, template: q };
      case "userContributions":
        return { kind, user: q };
    }
  }

  async function build(e: SubmitEvent) {
    e.preventDefault();
    if (!query.trim()) return;
    if (!session.site) {
      try {
        await session.connect();
      } catch {
        return;
      }
    }
    await session.buildList(source(), limit, replace ? "replace" : "append");
  }

  async function addPasted() {
    try {
      const titles = await api.parseTitles(pasted);
      session.addTitles(titles);
      session.notify("info", tn("log.added1", "log.addedMany", titles.length));
      pasted = "";
      pasting = false;
    } catch (e) {
      session.notify("error", errorMessage(e));
    }
  }

  const icons: Record<ItemStatus, string> = {
    pending: "○",
    current: "●",
    saved: "✓",
    skipped: "↷",
    error: "!",
      checked: "◇",
  };
</script>

<section class="panel">
  <div class="panel-header">
    <span class="panel-title">{t("list.title")}</span>
    <span class="badge">{formatNumber(session.counts.total)}</span>
    <div class="spacer"></div>
    <button class="btn small ghost" onclick={() => (pasting = !pasting)} title={t("list.pasteTitle")}>{t("list.paste")}</button>
  </div>

  <form class="builder" onsubmit={build}>
    <div class="row">
      <select bind:value={kind} aria-label={t("list.source")}>
        {#each sources as s (s)}<option value={s}>{t(`source.${s}` as MessageKey)}</option>{/each}
      </select>
      {#if kind === "category"}
        <select bind:value={depth} title={t("list.depth")} aria-label={t("list.depth")}>
          <option value={0}>{t("list.depth0")}</option>
          <option value={1}>{t("list.depth1")}</option>
          <option value={2}>{t("list.depthMany", { count: 2 })}</option>
          <option value={3}>{t("list.depthMany", { count: 3 })}</option>
        </select>
      {/if}
    </div>
    <input type="text" bind:value={query} placeholder={t(`source.${kind}.placeholder` as MessageKey)} spellcheck="false" />
    <div class="row">
      <label class="check small"><input type="checkbox" bind:checked={replace} /> {t("list.replace")}</label>
      <div class="spacer"></div>
      <input type="number" bind:value={limit} min="1" max="50000" title={t("list.limit")} class="limit" />
      <button class="btn primary small" type="submit" disabled={session.busy === "building" || !query.trim()}>
        {session.busy === "building" ? t("list.building") : t("list.make")}
      </button>
    </div>
  </form>

  {#if pasting}
    <div class="paste">
      <textarea class="mono" rows="6" bind:value={pasted} placeholder={t("list.pastePlaceholder")}></textarea>
      <div class="row">
        <div class="spacer"></div>
        <button class="btn small ghost" onclick={() => (pasting = false)}>{t("list.cancel")}</button>
        <button class="btn small primary" onclick={addPasted} disabled={!pasted.trim()}>{t("list.add")}</button>
      </div>
    </div>
  {/if}

  {#if session.items.length > 0}
    <div class="tools">
      <input type="search" bind:value={filter} placeholder={t("list.filter")} />
      <button class="btn small ghost" onclick={() => session.removeItems((i) => i.status === "saved" || i.status === "skipped")} title={t("list.cleanTitle")}>
        {t("list.clean")}
      </button>
      <button class="btn small ghost" onclick={() => session.addTitles([], "replace")} title={t("list.clearTitle")}>{t("list.clear")}</button>
    </div>
  {/if}

  <ul class="list scroll">
    {#each visible as { item, index } (item.title)}
      <li>
        <button
          class="item {item.status}"
          class:active={index === session.currentIndex}
          onclick={() => session.open(index)}
          title={item.note ?? item.title}
        >
          <span class="icon">{icons[item.status]}</span>
          <span class="title">{item.title}</span>
          {#if item.note}<span class="note">{item.note}</span>{/if}
        </button>
      </li>
    {:else}
      <li class="empty faint">
        {session.items.length ? t("list.noMatch") : t("list.empty")}
      </li>
    {/each}
  </ul>
</section>

<style>
  .builder,
  .paste {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--border);
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .row select:first-child {
    flex: 1;
  }

  .limit {
    width: 70px;
  }

  .small {
    font-size: 12px;
  }

  .tools {
    display: flex;
    gap: 4px;
    padding: 8px 12px;
    border-bottom: 1px solid var(--border);
  }

  .tools input {
    flex: 1;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 4px;
    flex: 1;
  }

  .item {
    display: grid;
    grid-template-columns: 16px 1fr auto;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 4px 8px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    text-align: left;
    cursor: pointer;
  }

  .item:hover {
    background: var(--surface-2);
  }

  .item.active {
    background: var(--accent-soft);
  }

  .icon {
    font-size: 11px;
    text-align: center;
    color: var(--text-faint);
  }

  .title {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    font-size: 11px;
    color: var(--text-faint);
    max-width: 90px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .current .icon {
    color: var(--accent);
  }

  .saved .icon {
    color: var(--ok);
  }

  .checked .icon {
    color: var(--accent);
  }

  .saved .title,
  .skipped .title {
    color: var(--text-muted);
  }

  .error .icon,
  .error .note {
    color: var(--danger);
    font-weight: 700;
  }

  .empty {
    padding: 24px 12px;
    text-align: center;
  }
</style>
