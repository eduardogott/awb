<script lang="ts">
  import type { Diff } from "../lib/types";

  let { diff }: { diff: Diff } = $props();
</script>

<div class="diff mono">
  {#each diff.hunks as hunk, h (h)}
    {#if h > 0}<div class="sep" aria-hidden="true">⋯</div>{/if}
    {#each hunk.lines as line, i (i)}
      <div class="line {line.kind}">
        <span class="num">{line.oldLine ?? ""}</span>
        <span class="num">{line.newLine ?? ""}</span>
        <span class="sign">{line.kind === "insert" ? "+" : line.kind === "delete" ? "−" : ""}</span>
        <span class="text"
          >{#each line.segments as seg, s (s)}{#if seg.emphasized}<mark>{seg.text}</mark>{:else}{seg.text}{/if}{/each}{#if line.segments.length === 0 || (line.segments.length === 1 && line.segments[0]?.text === "")}<span class="faint">⏎</span>{/if}</span
        >
      </div>
    {/each}
  {/each}
</div>

<style>
  .diff {
    line-height: 1.55;
  }

  .line {
    display: grid;
    grid-template-columns: 44px 44px 18px 1fr;
  }

  .num {
    padding-right: 8px;
    text-align: right;
    color: var(--text-faint);
    user-select: none;
    border-right: 1px solid var(--border);
    font-size: 11px;
    padding-top: 1px;
  }

  .sign {
    text-align: center;
    user-select: none;
    color: var(--text-faint);
  }

  .text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    padding-right: 12px;
  }

  .insert {
    background: var(--ins-bg);
  }

  .insert .sign {
    color: var(--ok);
  }

  .insert mark {
    background: var(--ins-emph);
  }

  .delete {
    background: var(--del-bg);
  }

  .delete .sign {
    color: var(--danger);
  }

  .delete mark {
    background: var(--del-emph);
  }

  mark {
    color: inherit;
    border-radius: 2px;
  }

  .equal .text {
    color: var(--text-muted);
  }

  .sep {
    padding: 2px 0 2px 106px;
    color: var(--text-faint);
    background: var(--surface-2);
    border-block: 1px solid var(--border);
  }
</style>
