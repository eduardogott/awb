<script lang="ts">
  import { t, ui } from "../lib/i18n/index.svelte";
  import { library } from "../lib/library.svelte";
  import { overlays } from "../lib/overlays.svelte";
  import { session } from "../lib/session.svelte";
  import { updater } from "../lib/updater.svelte";

  let { onclose }: { onclose: () => void } = $props();

  interface Action {
    id: string;
    label: string;
    hint?: string;
    run: () => void;
    enabled?: boolean;
  }

  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let query = $state("");
  let active = $state(0);

  const isMac = navigator.platform.toLowerCase().includes("mac");
  const mod = isMac ? "⌘" : "Ctrl+";

  const actions = $derived.by((): Action[] => {
    const list: Action[] = [
      {
        id: "start",
        label: session.running ? t("review.pause") : t("review.start"),
        hint: `${mod}Enter`,
        run: () => (session.running ? session.stop() : session.start()),
      },
      { id: "save", label: t("review.save"), hint: `${mod}S`, run: () => session.save(), enabled: session.canSave },
      { id: "skip", label: t("review.skip"), hint: `${mod}D`, run: () => session.skip(), enabled: !!session.page },
      { id: "undo", label: t("undo.action"), run: () => session.undoLast(), enabled: !!session.lastSave },
      { id: "mode-review", label: `${t("mode.label")}: ${t("mode.review")}`, run: () => session.setMode("review") },
      { id: "mode-dry", label: `${t("mode.label")}: ${t("mode.dryRun")}`, run: () => session.setMode("dryRun") },
      { id: "mode-bot", label: `${t("mode.label")}: ${t("mode.bot")}`, run: () => session.setMode("bot"), enabled: session.botAllowed },
      { id: "tester", label: t("tester.title"), run: () => (overlays.tester = { rule: null }) },
      { id: "library", label: t("library.title"), run: () => (overlays.library = "sets") },
      { id: "snippets", label: t("library.snippets"), run: () => (overlays.library = "snippets") },
      { id: "settings", label: t("settings.title"), run: () => (overlays.settings = true) },
      {
        id: "diff",
        label: ui.diffView === "split" ? t("diff.unified") : t("diff.split"),
        run: () => ui.setDiffView(ui.diffView === "split" ? "unified" : "split"),
      },
      { id: "theme", label: t("theme.toggle"), run: () => ui.cycleTheme() },
      {
        id: "lang",
        label: ui.locale === "pt" ? "Switch to English" : "Mudar para português",
        run: () => ui.setLanguage(ui.locale === "pt" ? "en" : "pt"),
      },
      { id: "update", label: t("update.checkNow"), run: () => updater.check(false) },
      {
        id: "clean",
        label: t("list.cleanTitle"),
        run: () => session.removeItems((i) => i.status === "saved" || i.status === "skipped"),
      },
      { id: "connect", label: session.site ? t("wiki.reconnect") : t("wiki.connect"), run: () => session.connect().catch(() => {}) },
    ];
    for (const e of library.entries) {
      if (e.file !== library.activeFile) list.push({ id: `set:${e.file}`, label: `${t("palette.openSet")}: ${e.name}`, run: () => library.open(e.file) });
    }
    return list.filter((a) => a.enabled !== false);
  });

  /** Subsequence fuzzy match, scored by how tight the match is. */
  function score(label: string, q: string): number {
    if (!q) return 1;
    const l = label.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
    const s = q.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
    if (l.includes(s)) return 100 - l.indexOf(s);
    let i = 0;
    let gaps = 0;
    for (const ch of l) {
      if (ch === s[i]) i++;
      else if (i > 0) gaps++;
      if (i === s.length) return 50 - gaps;
    }
    return 0;
  }

  const results = $derived(
    actions
      .map((a) => ({ a, s: score(a.label, query.trim()) }))
      .filter((x) => x.s > 0)
      .sort((x, y) => y.s - x.s)
      .map((x) => x.a),
  );

  $effect(() => {
    dialog.showModal();
    input.focus();
  });

  $effect(() => {
    query;
    active = 0;
  });

  function run(a: Action | undefined) {
    if (!a) return;
    dialog.close();
    a.run();
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      active = Math.min(results.length - 1, active + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === "Enter") {
      e.preventDefault();
      run(results[active]);
    }
  }
</script>

<dialog bind:this={dialog} {onclose} onclick={(e) => e.target === dialog && dialog.close()}>
  <input bind:this={input} type="text" bind:value={query} {onkeydown} placeholder={t("palette.placeholder")} aria-label={t("palette.placeholder")} />
  <ul role="listbox">
    {#each results as a, i (a.id)}
      <li role="option" aria-selected={i === active}>
        <button class:active={i === active} onmouseenter={() => (active = i)} onclick={() => run(a)}>
          <span>{a.label}</span>
          {#if a.hint}<kbd>{a.hint}</kbd>{/if}
        </button>
      </li>
    {:else}
      <li class="faint empty">{t("palette.none")}</li>
    {/each}
  </ul>
</dialog>

<style>
  dialog {
    width: min(560px, calc(100vw - 32px));
    margin-top: 12vh;
    padding: 0;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--text);
    box-shadow: var(--shadow);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 30%);
  }

  input {
    width: 100%;
    border: 0 !important;
    border-bottom: 1px solid var(--border) !important;
    border-radius: 0 !important;
    padding: 12px 14px !important;
    font-size: 14px;
    box-shadow: none !important;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 6px;
    max-height: 50vh;
    overflow: auto;
  }

  button {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 7px 10px;
    border: 0;
    border-radius: var(--radius-sm);
    background: none;
    text-align: left;
    cursor: pointer;
  }

  button.active {
    background: var(--accent-soft);
    color: var(--accent);
  }

  .empty {
    padding: 12px;
    text-align: center;
  }
</style>
