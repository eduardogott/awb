<script lang="ts">
  import { api } from "../lib/api";
  import { t } from "../lib/i18n/index.svelte";
  import type { Rule, RuleHit } from "../lib/types";

  let {
    rule = $bindable(),
    hit,
    first,
    last,
    onmove,
    onduplicate,
    onremove,
  }: {
    rule: Rule;
    hit: RuleHit | undefined;
    first: boolean;
    last: boolean;
    onmove: (delta: number) => void;
    onduplicate: () => void;
    onremove: () => void;
  } = $props();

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
      <span class="badge" class:ok={hit.replacements > 0} title={t("rule.hitsTitle")}>{hit.replacements}</span>
    {/if}
    <div class="menu">
      <button class="btn ghost small icon" onclick={() => onmove(-1)} disabled={first} title={t("rule.moveUp")} aria-label={t("rule.moveUp")}>↑</button>
      <button class="btn ghost small icon" onclick={() => onmove(1)} disabled={last} title={t("rule.moveDown")} aria-label={t("rule.moveDown")}>↓</button>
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
