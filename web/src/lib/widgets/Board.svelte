<script lang="ts">
  /** The person's widgets on a grid; in edit mode they move, resize, double, change and go. */
  import { Button, DashboardGrid, WidgetPicker, pushToast, pushUndo, type MenuItem } from '@aelytud/kronos-ui';
  import { tick, untrack } from 'svelte';
  import { MAX_WIDGETS, moveItem, type Widget } from '$lib/home.js';
  import { change, duplicateWidget, forgetSteps, history, home, newId, redo, setContent, undo } from '$lib/state/home.svelte.js';
  import Shown, { type WidgetWorld } from './Widget.svelte';
  import WidgetForm from './WidgetForm.svelte';
  import { limitsOf, styleOf, typeOf, usableTypes, type WidgetType } from './catalog.js';

  interface Props {
    world: WidgetWorld;
    /** Widgets the server has data for. */
    available: string[];
    isAdmin: boolean;
    editing: boolean;
  }
  let { world, available, isAdmin, editing = $bindable() }: Props = $props();

  const types = $derived(usableTypes(world.apps, available, isAdmin));
  const canShow = (w: Widget) => types.some((t) => t.kind === w.kind);
  const shown = $derived(home.widgets.filter(canShow).map((w) => ({ ...w, ...limitsOf(w) })));
  const isFull = $derived(home.widgets.length >= MAX_WIDGETS);

  function arrange(items: typeof shown): void {
    // Widgets of an app that is out of reach right now keep their place in the document.
    const next = items.map(({ minW: _w, minH: _h, ...w }) => w);
    let at = 0;
    const widgets = home.widgets.flatMap((w) => (canShow(w) ? (next[at] ? [next[at++]!] : []) : [w]));
    change({ widgets });
  }
  $effect(() => {
    if (editing) untrack(forgetSteps);
  });

  // --- Adding and setting up ---------------------------------------------------------------------
  let open = $state(false);
  let picked = $state<WidgetType | null>(null);
  let editingId = $state<string | null>(null);
  let title = $state('');
  let config = $state.raw<Record<string, unknown>>({});

  export function add(): void {
    if (isFull) return void pushToast({ title: `There is room for ${MAX_WIDGETS} widgets`, description: 'Remove one to add another.', tone: 'warning' });
    editingId = null;
    picked = null;
    editing = true;
    open = true;
  }
  function setUp(w: Widget): void {
    const type = typeOf(w.kind);
    if (!type) return;
    editingId = w.id;
    title = w.title;
    config = $state.snapshot(w.config);
    picked = { ...type, w: w.w, h: w.h };
    open = true;
  }
  /** Another look brings its own size, unless the size was chosen by hand and still fits. */
  function pickStyle(value: string): void {
    if (!picked) return;
    const before = styleOf({ kind: picked.kind, config });
    config = { ...config, style: value };
    const now = styleOf({ kind: picked.kind, config })!;
    const isUsual = before?.w === picked.w && before.h === picked.h;
    picked = { ...picked, w: isUsual ? now.w : Math.max(picked.w, now.minW), h: isUsual ? now.h : Math.max(picked.h, now.minH) };
  }
  async function save(type: WidgetType): Promise<void> {
    const made = { kind: type.kind, title: title.trim(), w: type.w, h: type.h, config };
    const id = editingId ?? newId(type.kind);
    change({ widgets: editingId ? home.widgets.map((w) => (w.id === id ? { id, ...made } : w)) : [...home.widgets, { id, ...made }] });
    const isNew = !editingId;
    open = false;
    picked = null;
    if (isNew) await reveal(id);
  }
  async function reveal(id: string): Promise<void> {
    await tick();
    const cell = document.querySelector<HTMLElement>(`.u-dgrid-cell[data-id="${CSS.escape(id)}"]`);
    cell?.scrollIntoView({ block: 'center', behavior: 'smooth' });
    // The picker gives the focus back first.
    setTimeout(() => cell?.querySelector<HTMLElement>('.u-dgrid-handle')?.focus({ preventScroll: true }), 60);
  }
  const draft = (type: WidgetType, isSet: boolean): Widget => ({ id: `draft-${type.kind}`, kind: type.kind, title: isSet ? title.trim() : '', w: type.w, h: type.h, config: isSet ? config : {} });
  const nameOf = (w: Widget) => w.title || typeOf(w.kind)?.label || w.kind;

  // --- Menu and keys -----------------------------------------------------------------------------
  function double(id: string): void {
    if (isFull) return void add();
    const copy = duplicateWidget(id);
    if (copy) void reveal(copy.id);
  }
  function removed(w: Widget): void {
    const { id, kind, title, w: width, h, config } = $state.snapshot(w) as Widget;
    const at = home.widgets.findIndex((x) => x.id === id);
    pushUndo(`${nameOf(w)} removed`, () => {
      if (!home.widgets.some((x) => x.id === id)) change({ widgets: home.widgets.toSpliced(at < 0 ? home.widgets.length : at, 0, { id, kind, title, w: width, h, config }) });
    });
  }
  const patch = (id: string, to: Partial<Widget>) => change({ widgets: home.widgets.map((w) => (w.id === id ? { ...w, ...to } : w)) });

  /** The right-click menu of a widget; the page opens it. */
  export function menuFor(target: HTMLElement): MenuItem[] | null {
    const id = target.closest<HTMLElement>('.u-dgrid-cell')?.dataset.id;
    const at = home.widgets.findIndex((w) => w.id === id);
    const w = home.widgets[at];
    if (!w) return null;
    const head: MenuItem[] = [{ heading: nameOf(w) }, { label: 'Set up', onSelect: () => setUp(w) }, { label: 'Duplicate', shortcut: editing ? 'D' : undefined, onSelect: () => double(w.id) }];
    const { minW, minH } = limitsOf(w);
    // On a phone every widget is as wide as the page.
    const isStacked = target.closest('.u-dgrid')?.classList.contains('is-stacked') ?? false;
    return [
      ...head,
      { separator: true },
      ...(editing
        ? [
            { label: 'Move forward', disabled: at === 0, onSelect: () => change({ widgets: moveItem(home.widgets, at, at - 1) }) },
            { label: 'Move back', disabled: at === home.widgets.length - 1, onSelect: () => change({ widgets: moveItem(home.widgets, at, at + 1) }) },
            ...(isStacked ? [] : [
              { label: 'Wider', disabled: w.w >= 12, onSelect: () => patch(w.id, { w: Math.min(12, w.w + 1) }) },
              { label: 'Narrower', disabled: w.w <= minW, onSelect: () => patch(w.id, { w: w.w - 1 }) }
            ]),
            { label: 'Taller', disabled: w.h >= 24, onSelect: () => patch(w.id, { h: w.h + 1 }) },
            { label: 'Shorter', disabled: w.h <= minH, onSelect: () => patch(w.id, { h: w.h - 1 }) }
          ]
        : [{ label: 'Edit all widgets', onSelect: () => (editing = true) }]),
      { separator: true },
      {
        label: 'Remove',
        danger: true,
        onSelect: () => {
          // First, while its place is still known.
          removed(w);
          change({ widgets: home.widgets.filter((x) => x.id !== w.id) });
        }
      }
    ];
  }
  function onkeydown(e: KeyboardEvent): void {
    if (!editing || open || (e.target as HTMLElement).closest('input, textarea, [role=dialog], [role=menu]')) return;
    const isMod = e.ctrlKey || e.metaKey;
    const key = e.key.toLowerCase();
    if (isMod && (key === 'y' || (key === 'z' && e.shiftKey))) redo();
    else if (isMod && key === 'z') undo();
    else if (key === 'escape') editing = false;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<svelte:window onkeydowncapture={onkeydown} />

{#snippet widget(w: Widget, mode: 'page' | 'example' | 'preview')}
  <Shown widget={w} {world} surface={home.surface} {mode} onsetup={mode === 'page' ? () => setUp(w) : undefined} onconfig={mode === 'page' ? (c) => setContent(w.id, c) : undefined} />
{/snippet}

{#if editing}
  <div class="bo-bar">
    <p><span class="bo-mouse">Drag to move, pull a corner to resize. Right click for more.</span><span class="bo-touch">Hold a widget to move, resize or change it.</span></p>
    <Button variant="ghost" icon="undo" disabled={!history.canUndo} onclick={undo}>Undo</Button>
    <Button variant="ghost" icon="redo" disabled={!history.canRedo} onclick={redo}>Redo</Button>
    <Button icon="plus" onclick={add}>Add widget</Button>
    <Button variant="primary" onclick={() => (editing = false)}>Done</Button>
  </div>
{/if}
{#if shown.length}
  <DashboardGrid items={shown} {editing} gap={home.spacing === 'dense' ? 8 : 16} rowHeight={home.spacing === 'dense' ? 60 : 56} name={nameOf} onchange={arrange} onremove={removed} onedit={setUp} onduplicate={(w) => double(w.id)}>
    {#snippet item(w)}{@render widget(w, 'page')}{/snippet}
  </DashboardGrid>
{:else if editing}
  <p class="bo-empty">No widgets yet. Add a clock, the weather, notes or something from your apps.</p>
{/if}

<WidgetPicker
  bind:open
  bind:picked
  options={types}
  editing={editingId !== null}
  description="Pick one to set it up. The pictures show examples."
  onpick={() => {
    title = '';
    config = {};
  }}
  onsave={(type) => void save(type)}
>
  {#snippet preview(type)}{@render widget(draft(type, false), 'example')}{/snippet}
  {#snippet live(type)}{@render widget(draft(type, true), 'preview')}{/snippet}
  {#snippet form(type)}<WidgetForm kind={type.kind} bind:title bind:config apps={world.apps} onstyle={pickStyle} />{/snippet}
</WidgetPicker>

<style>
  .bo-bar { position: sticky; top: var(--space-2); z-index: 5; display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-2); margin-bottom: var(--space-5); padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4); border-radius: var(--radius-lg); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); }
  .bo-bar p { flex: 1 1 220px; margin: 0; font-size: 14px; line-height: 20px; color: var(--ink-muted); }
  .bo-touch { display: none; }
  @media (hover: none) { .bo-mouse { display: none; } .bo-touch { display: inline; } }
  @media (max-width: 560px) {
    .bo-bar { justify-content: flex-end; padding-left: var(--space-2); }
    .bo-bar p { flex-basis: 100%; padding: var(--space-1) var(--space-2) 0; }
  }
  .bo-empty { margin: 0; padding: var(--space-8); border-radius: var(--radius-lg); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line); font-size: 14px; color: var(--ink-muted); text-align: center; }
</style>
