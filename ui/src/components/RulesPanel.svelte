<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import RuleCard from "./RuleCard.svelte";
  import { api, errorMessage } from "../lib/api";
  import { newRule, session } from "../lib/session.svelte";
  import { t } from "../lib/i18n/index.svelte";

  let tab = $state<"rules" | "options">("rules");

  const hitsById = $derived(new Map((session.result?.hits ?? []).map((h) => [h.ruleId, h])));
  const enabledCount = $derived(session.ruleset.rules.filter((r) => r.enabled).length);

  const jsonFilter = () => [{ name: t("rules.fileType"), extensions: ["json"] }];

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

  async function importSet() {
    const path = await open({ filters: jsonFilter(), multiple: false });
    if (typeof path !== "string") return;
    try {
      const set = await api.readRuleset(path);
      // Give rules from hand-written files stable ids.
      set.rules = set.rules.map((r) => ({ ...r, id: r.id || crypto.randomUUID() }));
      session.ruleset = set;
      session.notify("success", t("rules.loaded", { name: set.name || t("rules.untitledSet"), count: set.rules.length }));
    } catch (e) {
      session.notify("error", t("rules.importFailed", { error: errorMessage(e) }));
    }
  }

  async function exportSet() {
    const name = (session.ruleset.name || t("rules.defaultFileName")).replace(/[^\w.-]+/g, "-");
    const path = await save({ filters: jsonFilter(), defaultPath: `${name}.json` });
    if (!path) return;
    try {
      await api.writeRuleset(path, $state.snapshot(session.ruleset));
      session.notify("success", t("rules.exported", { path }));
    } catch (e) {
      session.notify("error", t("rules.exportFailed", { error: errorMessage(e) }));
    }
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
      <button role="tab" class:active={tab === "options"} aria-selected={tab === "options"} onclick={() => (tab = "options")}>{t("rules.optionsTab")}</button>
    </div>
    <div class="spacer"></div>
    {#if tab === "rules"}
      <button class="btn small ghost" onclick={importSet}>{t("rules.import")}</button>
      <button class="btn small ghost" onclick={exportSet}>{t("rules.export")}</button>
    {/if}
  </div>

  {#if tab === "rules"}
    <div class="setname">
      <input type="text" bind:value={session.ruleset.name} placeholder={t("rules.setName")} aria-label={t("rules.setName")} />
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
        />
      {:else}
        <p class="faint empty">{t("rules.none")}</p>
      {/each}
      <button class="btn add" onclick={add}>{t("rules.add")}</button>
      <p class="hint faint">{@html t("rules.hintHtml")}</p>
    </div>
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
    padding: 8px 12px 0;
  }

  .setname input {
    width: 100%;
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
