<script lang="ts">
  import { api, errorMessage } from "../lib/api";
  import { session, type ItemStatus } from "../lib/session.svelte";
  import type { PageListSource } from "../lib/types";

  type Kind = PageListSource["kind"];

  const sources: { kind: Exclude<Kind, "manual">; label: string; placeholder: string }[] = [
    { kind: "category", label: "Category", placeholder: "Category name" },
    { kind: "search", label: "Search", placeholder: 'e.g. insource:/teh\\b/' },
    { kind: "whatLinksHere", label: "What links here", placeholder: "Page title" },
    { kind: "transclusions", label: "Transclusions", placeholder: "Template name" },
    { kind: "linksOn", label: "Links on page", placeholder: "Page title" },
    { kind: "prefix", label: "Prefix", placeholder: "Title prefix" },
    { kind: "userContributions", label: "User contributions", placeholder: "Username" },
  ];

  let kind = $state<Exclude<Kind, "manual">>("category");
  let query = $state("");
  let depth = $state(0);
  let limit = $state(500);
  let replace = $state(false);
  let filter = $state("");
  let pasting = $state(false);
  let pasted = $state("");

  const current = $derived(sources.find((s) => s.kind === kind)!);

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
      session.notify("info", `Added ${titles.length} pasted page${titles.length === 1 ? "" : "s"}`);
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
  };
</script>

<section class="panel">
  <div class="panel-header">
    <span class="panel-title">Pages</span>
    <span class="badge">{session.counts.total}</span>
    <div class="spacer"></div>
    <button class="btn small ghost" onclick={() => (pasting = !pasting)} title="Paste titles, [[links]] or URLs">Paste…</button>
  </div>

  <form class="builder" onsubmit={build}>
    <div class="row">
      <select bind:value={kind} aria-label="List source">
        {#each sources as s (s.kind)}<option value={s.kind}>{s.label}</option>{/each}
      </select>
      {#if kind === "category"}
        <select bind:value={depth} title="Subcategory depth" aria-label="Subcategory depth">
          <option value={0}>No subcats</option>
          <option value={1}>+1 level</option>
          <option value={2}>+2 levels</option>
          <option value={3}>+3 levels</option>
        </select>
      {/if}
    </div>
    <input type="text" bind:value={query} placeholder={current.placeholder} spellcheck="false" />
    <div class="row">
      <label class="check small"><input type="checkbox" bind:checked={replace} /> Replace list</label>
      <div class="spacer"></div>
      <input type="number" bind:value={limit} min="1" max="50000" title="Maximum pages" class="limit" />
      <button class="btn primary small" type="submit" disabled={session.busy === "building" || !query.trim()}>
        {session.busy === "building" ? "Building…" : "Make list"}
      </button>
    </div>
  </form>

  {#if pasting}
    <div class="paste">
      <textarea class="mono" rows="6" bind:value={pasted} placeholder={"One per line:\nTitle\n* [[Link|label]]\nhttps://en.wikipedia.org/wiki/Page"}></textarea>
      <div class="row">
        <div class="spacer"></div>
        <button class="btn small ghost" onclick={() => (pasting = false)}>Cancel</button>
        <button class="btn small primary" onclick={addPasted} disabled={!pasted.trim()}>Add</button>
      </div>
    </div>
  {/if}

  {#if session.items.length > 0}
    <div class="tools">
      <input type="search" bind:value={filter} placeholder="Filter…" />
      <button class="btn small ghost" onclick={() => session.removeItems((i) => i.status === "saved" || i.status === "skipped")} title="Remove saved & skipped">
        Clean
      </button>
      <button class="btn small ghost" onclick={() => session.addTitles([], "replace")} title="Clear list">Clear</button>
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
        {session.items.length ? "No pages match the filter." : "Build a list from a category, search or links — or paste titles."}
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
