<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n/index.svelte";
  import type { Condition, ConditionOp, ConditionSubject, Rule, RuleHit, RuleScope } from "../lib/types";

  let {
    rule = $bindable(),
    hit,
    first,
    last,
    onmove,
    onduplicate,
    onremove,
    ontest,
    onsnippet,
  }: {
    rule: Rule;
    hit: RuleHit | undefined;
    first: boolean;
    last: boolean;
    onmove: (delta: number) => void;
    onduplicate: () => void;
    onremove: () => void;
    ontest: () => void;
    onsnippet: () => void;
  } = $props();

  const subjects: ConditionSubject[] = ["title", "text", "namespace", "category", "template", "lua"];
  const ops: ConditionOp[] = ["contains", "notContains", "matches", "notMatches", "equals", "notEquals"];
  const scopes: RuleScope["kind"][] = ["everywhere", "outsideTemplates", "insideTemplates", "sections"];

  const advancedCount = $derived(
    (rule.scope?.kind && rule.scope.kind !== "everywhere" ? 1 : 0) +
      (rule.namespaces?.length ? 1 : 0) +
      (rule.conditions?.filter((c) => c.value.trim()).length ?? 0),
  );
  let showAdvanced = $state(false);

  function setScope(kind: RuleScope["kind"]) {
    rule.scope = kind === "sections" ? { kind, headings: "", includeLead: false } : { kind };
  }

  function addCondition() {
    rule.conditions = [...(rule.conditions ?? []), { subject: "text", op: "contains", value: "" } satisfies Condition];
  }

  function setNamespaces(v: string) {
    rule.namespaces = v
      .split(/[,\s]+/)
      .map((x) => Number.parseInt(x, 10))
      .filter((n) => Number.isFinite(n));
  }

  let error = $state<string | null>(null);

  // Validate the pattern as the user types (debounced).
  $effect(() => {
    const snapshot = $state.snapshot(rule);
    if (!snapshot.find) {
      error = null;
      return;
    }
    const t = setTimeout(async () => {
      try {
        error = (await api.validateRule(snapshot))?.message ?? null;
      } catch {
        error = null;
      }
    }, 200);
    return () => clearTimeout(t);
  });

  const runtimeError = $derived(hit?.error ?? null);
</script>

<article class="rule" class:disabled={!rule.enabled} class:invalid={!!error}>
  <div class="head">
    <input type="checkbox" class="toggle" bind:checked={rule.enabled} title={rule.enabled ? t("rule.disable") : t("rule.enable")} />
    <input class="name" type="text" bind:value={rule.name} placeholder={t("rule.namePlaceholder")} />
    {#if hit && rule.enabled}
      {#if hit.active === false}
        <span class="badge" title={t("rule.inactiveTitle")}>—</span>
      {:else}
        <span class="badge" class:ok={hit.replacements > 0} title={t("rule.hitsTitle")}>{hit.replacements}</span>
      {/if}
    {/if}
    <div class="menu">
      <button class="btn ghost small icon" onclick={() => onmove(-1)} disabled={first} title={t("rule.moveUp")} aria-label={t("rule.moveUp")}>↑</button>
      <button class="btn ghost small icon" onclick={() => onmove(1)} disabled={last} title={t("rule.moveDown")} aria-label={t("rule.moveDown")}>↓</button>
      <button class="btn ghost small icon" onclick={ontest} title={t("rule.test")} aria-label={t("rule.test")}>⚗</button>
      <button class="btn ghost small icon" onclick={onsnippet} title={t("rule.saveSnippet")} aria-label={t("rule.saveSnippet")}>☆</button>
      <button class="btn ghost small icon" onclick={onduplicate} title={t("rule.duplicate")} aria-label={t("rule.duplicate")}>⧉</button>
      <button class="btn ghost small icon" onclick={onremove} title={t("rule.delete")} aria-label={t("rule.delete")}>✕</button>
    </div>
  </div>

  <div class="io">
    <span class="lbl">{t("rule.find")}</span>
    <input class="mono" type="text" bind:value={rule.find} spellcheck="false" placeholder={rule.mode === "regex" ? t("rule.findRegexPlaceholder") : t("rule.findPlainPlaceholder")} />
    <span class="lbl">{t("rule.replace")}</span>
    <input class="mono" type="text" bind:value={rule.replace} spellcheck="false" placeholder={rule.mode === "regex" ? "$1, ${name}, $&" : t("rule.replacePlainPlaceholder")} />
  </div>

  <div class="flags">
    <button class="flag" class:on={rule.mode === "regex"} onclick={() => (rule.mode = rule.mode === "regex" ? "plain" : "regex")} title={t("rule.flagRegex")}>.*</button>
    <button class="flag" class:on={rule.caseSensitive} onclick={() => (rule.caseSensitive = !rule.caseSensitive)} title={t("rule.flagCase")}>Aa</button>
    <button class="flag" class:on={rule.multiline} onclick={() => (rule.multiline = !rule.multiline)} title={t("rule.flagMultiline")} disabled={rule.mode === "plain"}>^$</button>
    <button class="flag" class:on={rule.dotAll} onclick={() => (rule.dotAll = !rule.dotAll)} title={t("rule.flagDotAll")} disabled={rule.mode === "plain"}>.⏎</button>
    <label class="max" title={t("rule.maxTitle")}>
      {t("rule.max")} <input type="number" min="0" bind:value={rule.maxReplacements} />
    </label>
  </div>

  <button class="more" onclick={() => (showAdvanced = !showAdvanced)} aria-expanded={showAdvanced}>
    {showAdvanced ? "▾" : "▸"} {t("rule.scopeAndConditions")}
    {#if advancedCount}<span class="badge accent">{advancedCount}</span>{/if}
  </button>

  {#if showAdvanced}
    <div class="advanced">
      <label class="field">
        <span>{t("rule.scope")}</span>
        <select value={rule.scope?.kind ?? "everywhere"} onchange={(e) => setScope(e.currentTarget.value as RuleScope["kind"])}>
          {#each scopes as s (s)}<option value={s}>{t(`scope.${s}`)}</option>{/each}
        </select>
      </label>
      {#if rule.scope?.kind === "sections"}
        <div class="row">
          <input
            class="mono grow"
            type="text"
            placeholder={t("scope.headingsPlaceholder")}
            bind:value={rule.scope.headings}
            spellcheck="false"
          />
          <label class="check"><input type="checkbox" bind:checked={rule.scope.includeLead} /> {t("scope.includeLead")}</label>
        </div>
      {/if}
      <label class="field">
        <span>{t("rule.namespaces")}</span>
        <input
          type="text"
          value={(rule.namespaces ?? []).join(", ")}
          onchange={(e) => setNamespaces(e.currentTarget.value)}
          placeholder={t("rule.namespacesPlaceholder")}
        />
      </label>
      <div class="field">
        <span>{t("rule.conditions")}</span>
        {#each rule.conditions ?? [] as cond, i (i)}
          <div class="cond">
            <span class="faint">{i === 0 ? t("cond.if") : t("cond.and")}</span>
            <select bind:value={cond.subject}>
              {#each subjects as s (s)}<option value={s}>{t(`cond.subject.${s}`)}</option>{/each}
            </select>
            {#if cond.subject !== "lua"}
              <select bind:value={cond.op}>
                {#each ops as o (o)}<option value={o}>{t(`cond.op.${o}`)}</option>{/each}
              </select>
            {/if}
            <input
              class="mono grow"
              type="text"
              bind:value={cond.value}
              placeholder={cond.subject === "lua" ? t("cond.luaPlaceholder") : cond.subject === "namespace" ? "0" : ""}
              spellcheck="false"
            />
            <button
              class="btn ghost small icon"
              aria-label={t("rule.delete")}
              onclick={() => (rule.conditions = rule.conditions.filter((_, k) => k !== i))}>✕</button
            >
          </div>
        {/each}
        <button class="btn small ghost add-cond" onclick={addCondition}>{t("cond.add")}</button>
      </div>
    </div>
  {/if}

  {#if error}
    <p class="err mono">{error}</p>
  {:else if runtimeError}
    <p class="err">{runtimeError}</p>
  {/if}
</article>

<style>
  .rule {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    transition: border-color 0.12s, opacity 0.12s;
  }

  .rule:focus-within {
    border-color: var(--border-strong);
  }

  .rule.disabled {
    opacity: 0.55;
  }

  .rule.invalid {
    border-color: var(--danger);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .toggle {
    accent-color: var(--accent);
    margin: 0;
  }

  .name {
    flex: 1;
    border-color: transparent !important;
    background: transparent !important;
    font-weight: 600;
    padding: 2px 4px !important;
  }

  .name:hover,
  .name:focus {
    border-color: var(--border-strong) !important;
    background: var(--surface) !important;
  }

  .menu {
    display: flex;
    opacity: 0;
    transition: opacity 0.12s;
  }

  .rule:hover .menu,
  .rule:focus-within .menu {
    opacity: 1;
  }

  .io {
    display: grid;
    grid-template-columns: auto 1fr;
    align-items: center;
    gap: 6px 8px;
  }

  .lbl {
    font-size: 11px;
    color: var(--text-faint);
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.03em;
  }

  .flags {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .flag {
    min-width: 30px;
    height: 22px;
    padding: 0 6px;
    border-radius: 4px;
    border: 1px solid var(--border);
    background: transparent;
    font-family: var(--mono);
    font-size: 11px;
    color: var(--text-faint);
    cursor: pointer;
  }

  .flag.on {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 40%, transparent);
    color: var(--accent);
  }

  .flag:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .max {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 11px;
    color: var(--text-faint);
  }

  .max input {
    width: 54px;
    padding: 1px 4px;
  }

  .more {
    display: flex;
    align-items: center;
    gap: 6px;
    border: 0;
    background: none;
    padding: 0;
    font-size: 11.5px;
    color: var(--text-muted);
    cursor: pointer;
    align-self: flex-start;
  }

  .advanced {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    border-radius: var(--radius-sm);
    background: var(--surface-2);
  }

  .row,
  .cond {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .cond select {
    max-width: 110px;
    padding: 3px 4px;
  }

  .grow {
    flex: 1;
    min-width: 0;
  }

  .add-cond {
    align-self: flex-start;
  }

  .err {
    margin: 0;
    padding: 6px 8px;
    border-radius: var(--radius-sm);
    background: var(--danger-soft);
    color: var(--danger);
    font-size: 11.5px;
    white-space: pre-wrap;
  }
</style>
