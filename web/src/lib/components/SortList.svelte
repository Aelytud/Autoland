<script lang="ts" generics="T">
  import { tick, type Snippet } from 'svelte';
  import { flip } from 'svelte/animate';
  import { reducedMotion } from '@aelytud/kronos-ui';

  /** A list whose rows move by dragging the handle, or with the arrow keys while it has the focus. */
  interface Props {
    items: T[];
    key: (item: T) => string;
    name: (item: T) => string;
    onmove: (from: number, to: number) => void;
    row: Snippet<[T, number]>;
    label: string;
    /** Height of the part of a row that the handle belongs to. */
    rowHeight?: number;
  }
  let { items, key, name, onmove, row, label, rowHeight = 44 }: Props = $props();

  let listEl = $state<HTMLUListElement | null>(null);
  let dragged = $state<string | null>(null);
  let said = $state('');
  const at = (id: string) => items.findIndex((i) => key(i) === id);

  function onpointerdown(e: PointerEvent, id: string): void {
    if (e.button !== 0) return;
    e.preventDefault();
    (e.currentTarget as HTMLElement).focus();
    dragged = id;
  }
  function onpointermove(e: PointerEvent): void {
    if (dragged === null || !listEl) return;
    const from = at(dragged);
    const rows = [...listEl.children].map((r) => (r as HTMLElement).getBoundingClientRect());
    const to = rows.findIndex((r) => e.clientY >= r.top && e.clientY < r.bottom);
    // Only when the row would then lie under the pointer, or a tall neighbour makes both jump.
    if (from < 0 || to < 0 || to === from) return;
    const own = rows[from]!.height;
    if (to > from ? e.clientY > rows[to]!.bottom - own : e.clientY < rows[to]!.top + own) onmove(from, to);
  }
  function drop(): void {
    if (dragged === null) return;
    // A row that moved lost the focus on the way; the arrow keys go on from here.
    listEl?.children[at(dragged)]?.querySelector<HTMLElement>('.so-grip')?.focus({ preventScroll: true });
    dragged = null;
  }
  async function onkeydown(e: KeyboardEvent, id: string): Promise<void> {
    const step = e.key === 'ArrowUp' ? -1 : e.key === 'ArrowDown' ? 1 : 0;
    const from = at(id);
    if (!step || from + step < 0 || from + step >= items.length) return;
    e.preventDefault();
    e.stopPropagation();
    const button = e.currentTarget as HTMLElement;
    said = `${name(items[from]!)} moved to position ${from + step + 1} of ${items.length}`;
    onmove(from, from + step);
    await tick();
    button.focus();
  }
</script>

<svelte:window {onpointermove} onpointerup={drop} onpointercancel={() => (dragged = null)} />
<ul bind:this={listEl} class="so" class:is-dragging={dragged !== null} aria-label={label}>
  {#each items as item, i (key(item))}
    <li class:is-dragged={dragged === key(item)} animate:flip={{ duration: reducedMotion() ? 0 : 160 }}>
      <button type="button" class="so-grip" style:height="{rowHeight}px" aria-label="Move {name(item)}" title="Drag, or use the arrow keys" onpointerdown={(e) => onpointerdown(e, key(item))} onkeydown={(e) => void onkeydown(e, key(item))}>
        <svg viewBox="0 0 8 14" width="8" height="14" aria-hidden="true">{#each [1.5, 7, 12.5] as y (y)}<circle cx="1.5" cy={y} r="1.3" /><circle cx="6.5" cy={y} r="1.3" />{/each}</svg>
      </button>
      <div class="so-row">{@render row(item, i)}</div>
    </li>
  {/each}
</ul>
<span class="u-sr-only" aria-live="polite">{said}</span>

<style>
  .so { list-style: none; margin: 0; padding: 0; }
  .so.is-dragging { user-select: none; cursor: grabbing; }
  li { display: flex; align-items: flex-start; gap: var(--space-1); }
  li.is-dragged { position: relative; z-index: 1; border-radius: var(--radius-md); background: var(--bg-200); }
  .so-row { flex: 1; min-width: 0; }
  .so-grip { display: grid; place-items: center; flex: none; width: 24px; margin-left: -8px; padding: 0; border: 0; border-radius: var(--radius-sm); background: none; color: var(--ink-subtle); cursor: grab; touch-action: none; }
  .so-grip:hover { color: var(--ink); }
  .so-grip:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .is-dragging .so-grip { cursor: grabbing; }
  circle { fill: currentColor; }
</style>
