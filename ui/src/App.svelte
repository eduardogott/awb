<script lang="ts">
  import TopBar from "./components/TopBar.svelte";
  import ListPanel from "./components/ListPanel.svelte";
  import ReviewPanel from "./components/ReviewPanel.svelte";
  import RulesPanel from "./components/RulesPanel.svelte";
  import StatusBar from "./components/StatusBar.svelte";
  import UpdateBanner from "./components/UpdateBanner.svelte";
  import SettingsDialog from "./components/SettingsDialog.svelte";
  import LibraryDialog from "./components/LibraryDialog.svelte";
  import RegexTester from "./components/RegexTester.svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import { persist, session } from "./lib/session.svelte";
  import { ui } from "./lib/i18n/index.svelte";
  import { library } from "./lib/library.svelte";
  import { plugins } from "./lib/plugins.svelte";
  import { updater } from "./lib/updater.svelte";
  import { overlays } from "./lib/overlays.svelte";

  // Rule library, Lua plugins and (optionally) an update check at startup.
  void library.init();
  void plugins.init();
  if (ui.autoUpdate) setTimeout(() => void updater.check(true), 3000);

  // Save the active rule set to its library file shortly after any change.
  $effect(() => {
    JSON.stringify(session.ruleset);
    const timer = setTimeout(() => void library.saveActive(), 500);
    return () => clearTimeout(timer);
  });
  $effect(() => persist("automation", $state.snapshot(session.automation)));

  // Theme and document language follow the settings.
  $effect(() => {
    if (ui.theme === "auto") document.documentElement.removeAttribute("data-theme");
    else document.documentElement.dataset.theme = ui.theme;
  });
  $effect(() => {
    document.documentElement.lang = ui.locale === "pt" ? "pt-BR" : "en";
  });

  // Restore the page list from the previous run, then save it on every change.
  void session.restoreList();
  $effect(() => {
    JSON.stringify(session.items);
    const t = setTimeout(() => session.saveList(), 400);
    return () => clearTimeout(t);
  });

  // Persist configuration whenever it changes.
  $effect(() => persist("ruleset", $state.snapshot(session.ruleset)));
  $effect(() => persist("options", $state.snapshot(session.options)));
  $effect(() => persist("prefs", $state.snapshot(session.prefs)));

  // Live preview: re-run rules on the open page shortly after any edit.
  let first = true;
  $effect(() => {
    // Track deep changes to rules, options and plugins.
    JSON.stringify(session.ruleset);
    JSON.stringify(session.options);
    JSON.stringify(plugins.list);
    if (first) {
      first = false;
      return;
    }
    const t = setTimeout(() => session.refreshPreview(), 250);
    return () => clearTimeout(t);
  });

  function onKeydown(e: KeyboardEvent) {
    const mod = e.ctrlKey || e.metaKey;
    if (!mod) return;
    const key = e.key.toLowerCase();
    if (key === "k") {
      e.preventDefault();
      overlays.palette = !overlays.palette;
    } else if (key === "s") {
      e.preventDefault();
      void session.save();
    } else if (key === "d") {
      e.preventDefault();
      void session.skip();
    } else if (key === "enter") {
      e.preventDefault();
      if (session.running) session.stop();
      else session.start();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="app">
  <TopBar />
  <UpdateBanner />
  <main>
    <ListPanel />
    <ReviewPanel />
    <RulesPanel />
  </main>
  <StatusBar />
</div>

{#if overlays.settings}
  <SettingsDialog onclose={() => (overlays.settings = false)} />
{/if}
{#if overlays.library}
  <LibraryDialog initialTab={overlays.library} onclose={() => (overlays.library = null)} />
{/if}
{#if overlays.tester}
  {@const target = overlays.tester}
  <RegexTester
    rule={target.rule}
    onapply={target.index !== undefined
      ? (r) => {
          session.ruleset.rules[target.index!] = r;
        }
      : undefined}
    onclose={() => (overlays.tester = null)}
  />
{/if}
{#if overlays.palette}
  <CommandPalette onclose={() => (overlays.palette = false)} />
{/if}

<style>
  .app {
    display: grid;
    grid-template-rows: auto auto 1fr auto;
    height: 100%;
  }

  main {
    display: grid;
    grid-template-columns: minmax(240px, 300px) minmax(0, 1fr) minmax(320px, 420px);
    gap: 10px;
    padding: 10px;
    min-height: 0;
  }

  @media (max-width: 1180px) {
    main {
      grid-template-columns: 240px minmax(0, 1fr) 340px;
    }
  }
</style>
