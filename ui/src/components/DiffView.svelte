<script lang="ts">
  import type { Diff, DiffLine } from "../lib/types";

  let { diff, view = "unified" }: { diff: Diff; view?: "unified" | "split" } = $props();

  interface Row {
    left: DiffLine | null;
    right: DiffLine | null;
  }

  /** Pair each run of deletions with the insertions that follow it. */
  function rows(lines: DiffLine[]): Row[] {
    const out: Row[] = [];
    let i = 0;
    while (i < lines.length) {
      const line = lines[i]!;
      if (line.kind === "equal") {
        out.push({ left: line, right: line });
        i++;
        continue;
      }
      const dels: DiffLine[] = [];
      const ins: DiffLine[] = [];
      while (i < lines.length && lines[i]!.kind === "delete") dels.push(lines[i++]!);
      while (i < lines.length && lines[i]!.kind === "insert") ins.push(lines[i++]!);
      for (let k = 0; k < Math.max(dels.length, ins.length); k++) {
        out.push({ left: dels[k] ?? null, right: ins[k] ?? null });
      }
    }
    return out;
  }

  const isEmpty = (l: DiffLine) => l.segments.length === 0 || (l.segments.length === 1 && l.segments[0]?.text === "");
</script>

{#snippet text(line: DiffLine)}
  <span class="text"
    >{#each line.segments as seg, s (s)}{#if seg.emphasized}<mark>{seg.text}</mark>{:else}{seg.text}{/if}{/each}{#if isEmpty(line)}<span class="faint">⏎</span>{/if}</span
  >
{/snippet}

<div class="diff mono" class:split={view === "split"}>
  {#each diff.hunks as hunk, h (h)}
    {#if h > 0}<div class="sep" aria-hidden="true">⋯</div>{/if}
    {#if view === "unified"}
      {#each hunk.lines as line, i (i)}
        <div class="line {line.kind}">
          <span class="num">{line.oldLine ?? ""}</span>
          <span class="num">{line.newLine ?? ""}</span>
          <span class="sign">{line.kind === "insert" ? "+" : line.kind === "delete" ? "−" : ""}</span>
          {@render text(line)}
        </div>
      {/each}
    {:else}
      {#each rows(hunk.lines) as row, i (i)}
        <div class="row">
          <div class="cell {row.left ? (row.left.kind === 'equal' ? 'equal' : 'delete') : 'blank'}">
            <span class="num">{row.left?.oldLine ?? ""}</span>
            {#if row.left}{@render text(row.left)}{/if}
          </div>
          <div class="cell {row.right ? (row.right.kind === 'equal' ? 'equal' : 'insert') : 'blank'}">
            <span class="num">{row.right?.newLine ?? ""}</span>
            {#if row.right}{@render text(row.right)}{/if}
          </div>
        </div>
      {/each}
    {/if}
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

  .row {
    display: grid;
    grid-template-columns: 1fr 1fr;
  }

  .cell {
    display: grid;
    grid-template-columns: 44px 1fr;
    min-width: 0;
  }

  .cell + .cell {
    border-left: 1px solid var(--border);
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
    padding: 0 12px 0 6px;
  }

  .line .text {
    padding-left: 0;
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

  .blank {
    background: var(--surface-2);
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

  .split .sep {
    padding-left: 50px;
  }
</style>
