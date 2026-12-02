<script lang="ts">
  import RuleCard from "./RuleCard.svelte";
  import FixesTab from "./FixesTab.svelte";
  import PluginsTab from "./PluginsTab.svelte";
  import LibraryDialog from "./LibraryDialog.svelte";
  import RegexTester from "./RegexTester.svelte";
  import { library } from "../lib/library.svelte";
  import { newRule, session } from "../lib/session.svelte";
  import { t } from "../lib/i18n/index.svelte";
  import { overlays } from "../lib/overlays.svelte";
  import type { Rule } from "../lib/types";

  let tab = $state<"rules" | "fixes" | "lua" | "options">("rules");

  const hitsById = $derived(new Map((session.result?.hits ?? []).map((h) => [h.ruleId, h])));
  const enabledCount = $derived(session.ruleset.rules.filter((r) => r.enabled).length);

  function add() {
    session.ruleset.rules.push(newRule());
  }

  function move(index: number, delta: number) {
    const rules = session.ruleset.rules;
    const target = index + delta;
    if (target < 0 || target >= rules.length) return;
    [rules[index], rules[target]] = [rules[target]!, rules[index]!];
  }

  function duplicate(index: number) {
    const src = $state.snapshot(session.ruleset.rules[index]!);
    session.ruleset.rules.splice(index + 1, 0, { ...src, id: crypto.randomUUID(), name: src.name ? t("rules.copyOf", { name: src.name }) : "" });
  }

  function remove(index: number) {
    session.ruleset.rules.splice(index, 1);
  }

  function applyTested(index: number, r: Rule) {
    session.ruleset.rules[index] = r;
  }

  function nullable(value: string): string | null {
    return value.trim() ? value : null;
  }
</script>

<section class="panel">
  <div class="panel-header">
    <div class="seg" role="tablist">
      <button role="tab" class:active={tab === "rules"} aria-selected={tab === "rules"} onclick={() => (tab = "rules")}>
        {t("rules.tab")} <span class="faint">{enabledCount}/{session.ruleset.rules.length}</span>
      </button>
      <button role="tab" class:active={tab === "fixes"} aria-selected={tab === "fixes"} onclick={() => (tab = "fixes")}>{t("fixes.tab")}</button>
      <button role="tab" class:active={tab === "lua"} aria-selected={tab === "lua"} onclick={() => (tab = "lua")}>{t("lua.tab")}</button>
      <button role="tab" class:active={tab === "options"} aria-selected={tab === "options"} onclick={() => (tab = "options")}>{t("rules.optionsTab")}</button>
    </div>
    <div class="spacer"></div>
    {#if tab === "rules"}
      <button class="btn small ghost icon" onclick={() => (overlays.tester = { rule: null })} title={t("tester.title")} aria-label={t("tester.title")}>⚗</button>
    {/if}
  </div>

  {#if tab === "rules"}
    <div class="setname">
      <input type="text" bind:value={session.ruleset.name} placeholder={t("rules.setName")} aria-label={t("rules.setName")} />
      <button class="btn small" onclick={() => (overlays.library = "sets")} title={t("library.title")}>
        {t("library.button")}{#if library.entries.length > 1}&nbsp;<span class="faint">{library.entries.length}</span>{/if}
      </button>
    </div>
    <div class="rules scroll">
      {#each session.ruleset.rules as rule, i (rule.id)}
        <RuleCard
          bind:rule={session.ruleset.rules[i]!}
          hit={hitsById.get(rule.id)}
          first={i === 0}
          last={i === session.ruleset.rules.length - 1}
          onmove={(d) => move(i, d)}
          onduplicate={() => duplicate(i)}
          onremove={() => remove(i)}
          ontest={() => (overlays.tester = { rule: $state.snapshot(rule), index: i })}
          onsnippet={() => library.addSnippet(rule)}
        />
      {:else}
        <p class="faint empty">{t("rules.none")}</p>
      {/each}
      <div class="add-row">
        <button class="btn add" onclick={add}>{t("rules.add")}</button>
        <button class="btn add" onclick={() => (overlays.library = "snippets")}>{t("snippets.button")}</button>
      </div>
      <p class="hint faint">{@html t("rules.hintHtml")}</p>
    </div>
  {:else if tab === "fixes"}
    <FixesTab />
  {:else if tab === "lua"}
    <PluginsTab />
  {:else}
    <div class="options scroll">
      <fieldset>
        <legend>{t("options.protect")}</legend>
        <label class="check"><input type="checkbox" bind:checked={session.options.protect.comments} /> {t("options.comments")} <code>&lt;!-- --&gt;</code></label>
        <label class="check"><input type="checkbox" bind:checked={session.options.protect.nowiki} /> <code>&lt;nowiki&gt;</code>, <code>&lt;pre&gt;</code></label>
        <label class="check"><input type="checkbox" bind:checked={session.options.protect.code} /> <code>&lt;syntaxhighlight&gt;</code>, <code>&lt;source&gt;</code>, <code>&lt;code&gt;</code></label>
        <label class="check"><input type="checkbox" bind:checked={session.options.protect.math} /> <code>&lt;math&gt;</code>, <code>&lt;chem&gt;</code></label>
      </fieldset>

      <fieldset>
        <legend>{t("options.skip")}</legend>
        <label class="check"><input type="checkbox" bind:checked={session.options.skip.ifNoChange} /> {t("options.skipNoChange")}</label>
        <label class="check"><input type="checkbox" bind:checked={session.options.skip.ifWhitespaceOnly} /> {t("options.skipWhitespace")}</label>
        <label class="check"><input type="checkbox" bind:checked={session.options.skip.ifInUse} /> {t("options.skipInUse")}</label>
        {#if session.options.skip.ifInUse}
          <label class="field sub">
            <span>{t("options.inUseTemplates")}</span>
            <input
              type="text"
              value={session.options.skip.inUseTemplates.join(", ")}
              onchange={(e) =>
                (session.options.skip.inUseTemplates = e.currentTarget.value
                  .split(",")
                  .map((s) => s.trim())
                  .filter(Boolean))}
              spellcheck="false"
            />
          </label>
        {/if}
        <label class="check"><input type="checkbox" bind:checked={session.options.skip.respectBots} /> {t("options.respectBots")}</label>
        <label class="check"><input type="checkbox" bind:checked={session.prefs.skipRedirects} /> {t("options.skipRedirects")}</label>
        <label class="check"><input type="checkbox" bind:checked={session.prefs.skipMissing} /> {t("options.skipMissing")}</label>
        <label class="field">
          <span>{t("options.skipIfMatches")}</span>
          <input
            class="mono"
            type="text"
            value={session.options.skip.ifContains ?? ""}
            oninput={(e) => (session.options.skip.ifContains = nullable(e.currentTarget.value))}
            placeholder={"\\{\\{[Ii]n use"}
            spellcheck="false"
          />
        </label>
        <label class="field">
          <span>{t("options.skipIfNotMatches")}</span>
          <input
            class="mono"
            type="text"
            value={session.options.skip.ifNotContains ?? ""}
            oninput={(e) => (session.options.skip.ifNotContains = nullable(e.currentTarget.value))}
            spellcheck="false"
          />
        </label>
      </fieldset>

      <fieldset>
        <legend>{t("auto.legend")}</legend>
        <p class="faint small">{t("auto.help")}</p>
        <label class="field">
          <span>{t("auto.editsPerMinute")}</span>
          <input type="number" min="0.5" max="60" step="0.5" bind:value={session.automation.editsPerMinute} />
        </label>
        <label class="field">
          <span>{t("auto.maxEdits")}</span>
          <input type="number" min="0" bind:value={session.automation.maxEdits} />
        </label>
        <label class="check"><input type="checkbox" bind:checked={session.automation.checkTalk} /> {t("auto.checkTalk")}</label>
        <label class="field">
          <span>{t("auto.stopPage")}</span>
          <input type="text" bind:value={session.automation.stopPage} placeholder={t("auto.stopPagePlaceholder")} spellcheck="false" />
        </label>
      </fieldset>

      <fieldset>
        <legend>{t("options.diff")}</legend>
        <label class="field">
          <span>{t("options.contextLines")}</span>
          <input type="number" min="0" max="20" bind:value={session.options.diffContext} />
        </label>
      </fieldset>
    </div>
  {/if}
</section>

<style>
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
    font-weight: 500;
    color: var(--text-muted);
  }

  .seg button.active {
    background: var(--surface);
    color: var(--text);
    box-shadow: 0 1px 2px rgb(0 0 0 / 10%);
  }

  .setname {
    display: flex;
    gap: 6px;
    padding: 8px 12px 0;
  }

  .add-row {
    display: flex;
    gap: 6px;
  }

  .add-row .add {
    flex: 1;
  }

  .small {
    font-size: 11.5px;
    margin: 0;
  }

  .setname input {
    flex: 1;
    min-width: 0;
    font-weight: 600;
  }

  .rules,
  .options {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px 12px 14px;
  }

  .add {
    border-style: dashed;
  }

  .empty {
    text-align: center;
    margin: 16px 0 4px;
  }

  .hint {
    font-size: 11.5px;
    margin: 4px 2px 0;
  }

  code,
  .hint :global(code) {
    font-family: var(--mono);
    font-size: 11px;
    padding: 0 3px;
    border-radius: 3px;
    background: var(--surface-2);
  }

  fieldset {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
    padding: 10px 12px 12px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }

  legend {
    padding: 0 4px;
    font-weight: 600;
    font-size: 12px;
    color: var(--text-muted);
  }

  .field.sub {
    margin-left: 22px;
  }

  .field input[type="number"] {
    width: 80px;
  }
</style>
