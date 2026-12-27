<script lang="ts">
  /**
   * The page itself: sections and widgets on one grid. In edit mode they move, resize and go,
   * widgets also double and change.
   */
  import { Button, DashboardGrid, WidgetPicker, placeCards, pushToast, pushUndo, type MenuItem } from '@aelytud/kronos-ui';
  import { tick, untrack, type Snippet } from 'svelte';
  import { COLUMNS, MAX_ROWS, MAX_WIDGETS, MIN_SECTION, rowsOf, sectionTitle, type Place, type Section, type Widget } from '$lib/home.js';
  import { change, duplicateWidget, forgetSteps, history, home, newId, redo, setContent, undo } from '$lib/state/home.svelte.js';
  import Shown, { type WidgetWorld } from './Widget.svelte';
  import WidgetForm from './WidgetForm.svelte';
  import { appNameOf, limitsOf, styleOf, typeOf, usableTypes, type WidgetType } from './catalog.js';

  interface Props {
    world: WidgetWorld;
    /** Widgets the server has data for. */
    available: string[];
    isAdmin: boolean;
    editing: boolean;
    /** The sections that have something to show. */
    sections: Section[];
    section: Snippet<[Section]>;
    /** Opens the settings of one section, or the list of them. */
    onsection: (id: string | null) => void;
  }
  let { world, available, isAdmin, editing = $bindable(), sections, section, onsection }: Props = $props();

  const types = $derived(usableTypes(world.apps, available, isAdmin));
  const isOpen = (w: Widget) => types.some((t) => t.kind === w.kind);
  /** One whose app was taken away stays and says so; what the server has no data for is left out. */
  const canShow = (w: Widget) => isOpen(w) || w.kind === 'cluster' || appNameOf(w.kind) !== null;
  interface Tile extends Place {
    id: string;
    w: number;
    h: number;
    minW: number;
    minH?: number;
    maxH?: number;
    auto?: boolean;
    widget?: Widget;
    section?: Section;
  }
  /** Ids of sections and widgets may be the same. */
  const idOf = (s: Section) => `section:${s.id}`;
  const placeOf = ({ x, y, order }: Place): Place => ({ x, y, order });
  const tiles = $derived<Tile[]>([
    ...home.widgets.filter(canShow).map((w) => ({ id: w.id, ...placeOf(w), w: w.w, h: w.h, ...limitsOf(w), maxH: MAX_ROWS, widget: w })),
    ...sections.map((s) => ({ id: idOf(s), ...placeOf(s), w: s.w, h: s.h, minW: MIN_SECTION, auto: true, section: s }))
  ]);
  const rows = $derived(rowsOf(home.spacing));
  const isFull = $derived(home.widgets.length >= MAX_WIDGETS);

  /**
   * Writes down where the tiles stand. What is not on the page right now, such as a widget of an
   * app that is out of reach or an empty section, keeps its place; a tile that is gone was removed.
   */
  function arrange(items: Tile[]): void {
    const now = new Map(items.map((t) => [t.id, t]));
    const were = new Set(tiles.map((t) => t.id));
    const moved = <T extends Place & { w: number; h: number }>(it: T, t: Tile): T => {
      const next = { ...it, w: t.w, h: t.h };
      if (t.x !== undefined && t.y !== undefined) Object.assign(next, { x: t.x, y: t.y });
      if (t.order !== undefined) next.order = t.order;
      return next;
    };
    change({
      widgets: home.widgets.flatMap((w) => (now.has(w.id) ? [moved(w, now.get(w.id)!)] : were.has(w.id) ? [] : [w])),
      sections: home.sections.map((s) => (now.has(idOf(s)) ? moved(s, now.get(idOf(s))!) : were.has(idOf(s)) ? { ...s, isShown: false } : s))
    });
  }

  // --- Places, as they are on the screen -----------------------------------------------------------
  let root = $state<HTMLDivElement | null>(null);
  const cells = (): HTMLElement[] => [...(root?.querySelectorAll<HTMLElement>('.u-dgrid-cell') ?? [])];
  const isStacked = (): boolean => root?.querySelector('.u-dgrid')?.classList.contains('is-stacked') ?? false;
  /** The tiles with the size and place they really have; sections are as high as what they hold. */
  function standing(): Tile[] {
    const at = new Map(cells().map((el) => [el.dataset.id, el]));
    return tiles.map((t) => {
      const [y = 1, h = t.h] = at.get(t.id)?.style.gridRow.match(/\d+/g)?.map(Number) ?? [];
      const [x = 1, w = t.w] = at.get(t.id)?.style.gridColumn.match(/\d+/g)?.map(Number) ?? [];
      return { ...t, x: x - 1, y: y - 1, w, h };
    });
  }
  /** Puts one tile somewhere, the others make room. */
  function settle(list: Tile[], id: string): Tile[] {
    const at = placeCards(list.map(({ id, x, y, w, h }) => ({ id, x, y, w, h })), COLUMNS, { gravity: !home.keepsGaps, first: id });
    return list.map((t) => ({ ...t, x: at.get(t.id)!.x, y: at.get(t.id)!.y }));
  }
  function moveTile(id: string, to: Partial<Tile>): void {
    arrange(settle(standing().map((t) => (t.id === id ? { ...t, ...to } : t)), id));
  }
  /** In the single column of a phone. */
  function shift(id: string, by: number): void {
    const ids = cells().map((el) => el.dataset.id);
    const from = ids.indexOf(id);
    if (from < 0 || !ids[from + by]) return;
    ids.splice(from + by, 0, ...ids.splice(from, 1));
    arrange(tiles.map((t) => ({ ...t, order: ids.indexOf(t.id) })));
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
    if (!type || !isOpen(w)) return;
    editingId = w.id;
    title = w.title;
    config = $state.snapshot(w.config);
    picked = { ...type, w: w.w, h: w.h };
    open = true;
  }
  /** Another look brings its own size, unless the size was chosen by hand and still fits. */
  const pickStyle = (value: string): void => restyle({ ...config, style: value });
  function restyle(next: Record<string, unknown>): void {
    if (!picked) return;
    const before = styleOf({ kind: picked.kind, config });
    config = next;
    const now = styleOf({ kind: picked.kind, config })!;
    const isUsual = before?.w === picked.w && before.h === picked.h;
    picked = { ...picked, w: isUsual ? now.w : Math.max(picked.w, now.minW), h: isUsual ? now.h : Math.max(picked.h, now.minH) };
  }
  const madeOf = (type: WidgetType) => ({ kind: type.kind, title: title.trim(), w: type.w, h: type.h, config });
  // A widget that is already on the page changes along with the form; there is nothing to save.
  $effect(() => {
    if (!open || !editingId || !picked) return;
    const [id, made] = [editingId, madeOf(picked)];
    untrack(() => change({ widgets: home.widgets.map((w) => (w.id === id ? { ...w, ...made } : w)) }, `set up ${id}`));
  });
  /** What someone wrote is no setting. */
  const CONTENT = ['text', 'items'];
  const contentOf = (kind: string, c: Record<string, unknown>) => (kind === 'note' || kind === 'todo' ? Object.fromEntries(CONTENT.filter((k) => k in c).map((k) => [k, c[k]])) : {});
  const fresh = $derived(picked ? { ...typeOf(picked.kind)?.start, ...contentOf(picked.kind, config) } : {});
  const isFresh = $derived(!title.trim() && JSON.stringify(Object.entries(fresh).sort()) === JSON.stringify(Object.entries(config).sort()));
  function reset(): void {
    const id = editingId;
    const before = $state.snapshot(home.widgets.find((w) => w.id === id));
    if (!picked || !before) return;
    title = '';
    restyle({ ...fresh });
    pushUndo(`${typeOf(before.kind)?.label ?? 'Widget'} reset`, () => {
      change({ widgets: home.widgets.map((w) => (w.id === id ? { ...w, title: before.title, w: before.w, h: before.h, config: before.config } : w)) });
      if (open && editingId === id) setUp(before);
    });
  }
  async function save(type: WidgetType): Promise<void> {
    const id = newId(type.kind);
    change(addTo({ id, ...madeOf(type) }));
    open = false;
    picked = null;
    await reveal(id);
  }
  /** Where the person is looking, so nobody has to search for the new one. */
  function addTo(w: Widget): Pick<typeof home, 'widgets' | 'sections'> {
    if (isStacked() || !cells().length) return { widgets: [...home.widgets, w], sections: home.sections };
    const top = cells().filter((el) => el.getBoundingClientRect().top > 60).map((el) => Number.parseInt(el.style.gridRow, 10) - 1);
    const tile: Tile = { id: w.id, x: 0, y: top.length ? Math.min(...top) : 0, w: w.w, h: w.h, minW: 1, widget: w };
    const at = new Map(settle([...standing(), tile], w.id).map((t) => [t.id, t]));
    const put = <T extends Place>(it: T, id: string): T => (at.has(id) ? { ...it, x: at.get(id)!.x, y: at.get(id)!.y } : it);
    return { widgets: [...home.widgets, w].map((x) => put(x, x.id)), sections: home.sections.map((s) => put(s, idOf(s))) };
  }
  async function reveal(id: string): Promise<void> {
    await tick();
    const cell = document.querySelector<HTMLElement>(`.u-dgrid-cell[data-id="${CSS.escape(id)}"]`);
    cell?.scrollIntoView({ block: 'center', behavior: 'smooth' });
    // The picker gives the focus back first.
    setTimeout(() => cell?.querySelector<HTMLElement>('.u-dgrid-handle')?.focus({ preventScroll: true }), 60);
  }
  const draft = (type: WidgetType, isSet: boolean): Widget => ({ id: `draft-${type.kind}`, kind: type.kind, title: isSet ? title.trim() : '', w: type.w, h: type.h, config: isSet ? config : { ...type.start } });
  const nameOf = (w: Widget) => w.title || typeOf(w.kind)?.label || w.kind;

  // --- Menu and keys -----------------------------------------------------------------------------
  function double(id: string): void {
    if (!home.widgets.some((w) => w.id === id && isOpen(w))) return;
    if (isFull) return void add();
    const copy = duplicateWidget(id);
    if (copy) void reveal(copy.id);
  }
  const nameOfTile = (t: Tile) => (t.section ? sectionTitle(t.section) : t.widget ? nameOf(t.widget) : t.id);
  /** Called before the tile leaves the document, while everything is still where it was. */
  function removed(t: Tile): void {
    const { widgets, sections } = $state.snapshot({ widgets: home.widgets, sections: home.sections });
    pushUndo(`${nameOfTile(t)} removed`, () => {
      // Back to its place, together with what moved up into it, unless more has changed since.
      const others = widgets.filter((w) => w.id !== t.id);
      const isSame = home.widgets.length === others.length && others.every((w) => home.widgets.some((x) => x.id === w.id));
      if (isSame) change({ widgets: widgets.map((w) => ({ ...w, config: home.widgets.find((x) => x.id === w.id)?.config ?? w.config })), sections });
      else if (t.section) change({ sections: home.sections.map((s) => (s.id === t.section!.id ? { ...s, isShown: true } : s)) });
      else change({ widgets: [...home.widgets, widgets.find((w) => w.id === t.id)!] });
    }, t.section ? 'It is still listed under Customize, Sections.' : undefined);
  }
  function drop(t: Tile): void {
    removed(t);
    arrange(isStacked() ? tiles.filter((x) => x.id !== t.id) : settle(standing().filter((x) => x.id !== t.id), ''));
  }

  function removeWidget(id: string): void {
    const t = tiles.find((x) => x.widget?.id === id);
    if (t) drop(t);
  }

  /** The right-click menu of a tile; the page opens it. */
  export function menuFor(target: HTMLElement): MenuItem[] | null {
    const cell = target.closest<HTMLElement>('.u-dgrid-cell');
    const t = tiles.find((x) => x.id === cell?.dataset.id);
    if (!t) return null;
    const { widget: w, section: s } = t;
    const editAll: MenuItem = { label: 'Arrange the page', onSelect: () => (editing = true) };
    const head: MenuItem[] = [{ heading: nameOfTile(t) }, ...(w && !isOpen(w) ? [] : [{ label: 'Set up', onSelect: () => (w ? setUp(w) : onsection(s!.id)) }])];
    if (w && isOpen(w)) head.push({ label: 'Duplicate', shortcut: editing ? 'D' : undefined, onSelect: () => double(w.id) });
    const remove: MenuItem = { label: s ? 'Hide' : 'Remove', danger: !s, onSelect: () => drop(t) };
    if (!editing) return [...head, { separator: true }, editAll, { separator: true }, remove];
    const isColumn = isStacked();
    const all = cells();
    const at = all.indexOf(cell!);
    const STEP = 3;
    return [
      ...head,
      { separator: true },
      ...(isColumn
        ? [
            { label: 'Move up', disabled: at === 0, onSelect: () => shift(t.id, -1) },
            { label: 'Move down', disabled: at === all.length - 1, onSelect: () => shift(t.id, 1) }
          ]
        : [
            { label: 'To the top', onSelect: () => moveTile(t.id, { y: 0 }) },
            { separator: true as const },
            { label: 'Wider', disabled: t.w >= COLUMNS, onSelect: () => widen(t, t.w + 1) },
            { label: 'Narrower', disabled: t.w <= t.minW, onSelect: () => widen(t, t.w - 1) },
            { label: 'Full width', disabled: t.w >= COLUMNS, onSelect: () => widen(t, COLUMNS) }
          ]),
      ...(w
        ? [
            { label: 'Taller', disabled: t.h >= MAX_ROWS, onSelect: () => heighten(t, t.h + STEP) },
            { label: 'Shorter', disabled: t.h <= (t.minH ?? 1), onSelect: () => heighten(t, t.h - STEP) }
          ]
        : []),
      { separator: true },
      remove
    ];
  }
  /** At the right edge it grows to the left. */
  const widen = (t: Tile, w: number) => moveTile(t.id, { w, x: Math.min(standing().find((x) => x.id === t.id)?.x ?? 0, COLUMNS - w) });
  function heighten(t: Tile, to: number): void {
    const h = Math.min(MAX_ROWS, Math.max(t.minH ?? 1, to));
    if (isStacked()) arrange(tiles.map((x) => (x.id === t.id ? { ...x, h } : x)));
    else moveTile(t.id, { h });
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
  <Shown widget={w} {world} surface={home.surface} {mode} isOpen={isOpen(w)} onsetup={mode === 'page' ? () => setUp(w) : undefined} onremove={mode === 'page' ? () => removeWidget(w.id) : undefined} onconfig={mode === 'page' ? (c) => setContent(w.id, c) : undefined} />
{/snippet}

{#if editing}
  <div class="bo-bar">
    <p><span class="bo-mouse">Drag anything to its place, pull a corner to resize. Right click for more.</span><span class="bo-touch">Drag the small tab to move, hold for more.</span></p>
    <Button variant="ghost" icon="undo" disabled={!history.canUndo} onclick={undo}>Undo</Button>
    <Button variant="ghost" icon="redo" disabled={!history.canRedo} onclick={redo}>Redo</Button>
    <Button icon="list" onclick={() => onsection(null)}>Sections</Button>
    <Button icon="plus" onclick={add}>Add widget</Button>
    <Button variant="primary" onclick={() => (editing = false)}>Done</Button>
  </div>
{/if}
{#if tiles.length}
  <div bind:this={root} class:is-editing={editing}>
    <DashboardGrid items={tiles} free gravity={!home.keepsGaps} columns={COLUMNS} {editing} rowHeight={rows.rowHeight} gap={rows.gap} name={nameOfTile} onchange={arrange} onremove={removed} onedit={(t) => (t.widget ? setUp(t.widget) : onsection(t.section!.id))} onduplicate={(t) => t.widget && double(t.id)} copyable={(t) => t.widget !== undefined && isOpen(t.widget)}>
      {#snippet item(t)}
        {#if t.section}<div class="bo-section">{@render section(t.section)}</div>{:else if t.widget}{@render widget(t.widget, 'page')}{/if}
      {/snippet}
    </DashboardGrid>
  </div>
{:else if editing}
  <p class="bo-empty">Nothing here yet. Add a clock, the weather, notes or something from your apps.</p>
{/if}

<WidgetPicker
  bind:open
  bind:picked
  options={types}
  rowHeight={rows.rowHeight}
  gap={rows.gap}
  editing={editingId !== null}
  autosave
  onreset={reset}
  canReset={!isFresh}
  description="Pick one to set it up. The pictures show examples."
  onpick={(type) => {
    title = '';
    config = { ...type.start };
  }}
  onsave={(type) => void save(type)}
>
  {#snippet preview(type)}{@render widget(draft(type, false), 'example')}{/snippet}
  {#snippet live(type)}{@render widget(draft(type, true), 'preview')}{/snippet}
  {#snippet form(type)}<WidgetForm kind={type.kind} bind:title bind:config apps={world.apps} onstyle={pickStyle} />{/snippet}
</WidgetPicker>

<style>
  .bo-section { padding-block: var(--space-2); }
  /* The frame in edit mode does not touch the text. */
  .is-editing .bo-section { padding-inline: var(--space-3); }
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
