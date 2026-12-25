<script lang="ts">
  import { AsciiLayer, Button, ColorPicker, ConfirmDialog, Drawer, FileDrop, Icon, Input, Segmented, Select, Slider, Switch, Tabs, ThemePicker, errorMessage, pushToast, readingOrder, type AsciiStyleId, Reveal, Swap, reveal } from '@aelytud/kronos-ui';
  import { ARTS } from '$lib/constellation.js';
  import { COLUMNS, FIRST_INK, PHOTOS, SECOND_COLOR, arrange, isOwnSection, moveItem, picture, placeApp, sectionTitle, type AppView, type Background, type Header, type Section, type Surface } from '$lib/home.js';
  import type { Purpose } from '$lib/purposes.js';
  import { change, exportHome, history, home, importHome, keepPicture, newId, pictureUrl, redo, resetLook, undo } from '$lib/state/home.svelte.js';
  import type { PortalApp } from '$lib/types/portal.js';
  import AppLogo from './AppLogo.svelte';
  import SortList from './SortList.svelte';

  import { tick } from 'svelte';

  interface Props {
    open: boolean;
    items: { app: PortalApp; purpose: Purpose }[];
    /** How apps look when nothing is chosen. */
    usualView: AppView;
    onarrange: () => void;
    /** Opens the settings of this section; an empty text the list of sections. */
    section?: string | null;
  }
  let { open = $bindable(), items, usualView, onarrange, section = $bindable(null) }: Props = $props();

  const TABS = [
    { value: 'banner', label: 'Banner' },
    { value: 'ground', label: 'Background' },
    { value: 'header', label: 'Header' },
    { value: 'page', label: 'Layout' },
    { value: 'sections', label: 'Sections' },
    { value: 'apps', label: 'Apps' }
  ];
  let tab = $state('banner');

  // Every control changes the page right away; the tag makes one drag of a slider one step back.
  const h = $derived(home.header);
  /** The banner and the page have the same choices, each its own values. */
  type Ground = 'background' | 'pageBackground';
  const ground = $derived<Ground>(tab === 'ground' ? 'pageBackground' : 'background');
  const b = $derived(home[ground]);
  const setB = (patch: Partial<Background>, where: Ground = ground) => change({ [where]: { ...home[where], ...patch } }, `${where} ${Object.keys(patch).join()}`);
  const setH = (patch: Partial<Header>) => change({ header: { ...home.header, ...patch } }, `header ${Object.keys(patch).join()}`);
  const setS = (id: string, patch: Partial<Section>) => change({ sections: home.sections.map((s) => (s.id === id ? { ...s, ...patch } : s)) }, `section ${id} ${Object.keys(patch).join()}`);

  const PHOTO_NAMES = { forest: 'Forest', peaks: 'Peaks', ocean: 'Ocean', stars: 'Stars' };
  const VIEWS = [{ value: 'cards', label: 'Cards' }, { value: 'compact', label: 'Rows' }, { value: 'tiles', label: 'Logos' }];

  // --- Own picture
  let problem = $state<string | null>(null);
  let isUploading = $state(false);
  async function pickPicture(files: File[]): Promise<void> {
    if (!files[0]) return;
    isUploading = true;
    problem = null;
    const where = ground;
    try {
      setB({ picture: await keepPicture(files[0]), source: 'custom' }, where);
    } catch (e) {
      problem = errorMessage(e);
    } finally {
      isUploading = false;
    }
  }
  function setAddress(raw: string): void {
    const value = raw.trim();
    problem = value && !picture(value) ? 'The address of a picture begins with https://' : null;
    if (!problem) setB({ picture: value || null });
  }

  // --- Sections and apps
  let opened = $state<string | null>(null);
  $effect(() => {
    if (section === null) return;
    tab = 'sections';
    opened = section || null;
    section = null;
    if (opened) void tick().then(() => document.querySelector('.cz-section.is-open')?.scrollIntoView({ block: 'nearest' }));
  });
  /** As they stand on the page. */
  const inOrder = $derived(home.sections.toSorted((a, b) => readingOrder(a, b)));
  const kept = $derived(items.map((x) => ({ ...x, id: x.app.id, purpose: x.purpose.kind })));
  const bySection = $derived(arrange(home.sections, kept));
  const sectionOf = (id: string) => [...bySection].find(([, list]) => list.some((x) => x.id === id))?.[0] ?? 'more';
  function addSection(): void {
    const id = newId('own');
    const first = inOrder.find((s) => s.kind === 'apps');
    const at = first ? home.sections.indexOf(first) : home.sections.length;
    change({ sections: home.sections.toSpliced(at, 0, { id, kind: 'apps', title: 'New section', isShown: true, view: '', apps: [], x: 0, y: first?.y ?? 0, w: COLUMNS, h: 8 }) });
    opened = id;
  }
  function moveApp(app: string, section: string): void {
    change({ sections: placeApp(home.sections, (bySection.get(section) ?? []).map((x) => x.id), app, section, null) });
  }
  function sortApps(section: string, from: number, to: number): void {
    setS(section, { apps: moveItem((bySection.get(section) ?? []).map((x) => x.id), from, to) });
  }
  const setShown = (id: string, isShown: boolean) => change({ hidden: isShown ? home.hidden.filter((x) => x !== id) : [...home.hidden, id] });
  const HINTS: Record<string, string> = { favorites: 'Apps with a star', recent: 'What you opened last on this device', guides: 'Where each kind of thing belongs' };
  const hintOf = (s: Section) => {
    const n = bySection.get(s.id)?.length ?? 0;
    return HINTS[s.kind] ?? (n ? `${n} ${n === 1 ? 'app' : 'apps'}` : 'Empty, so it is not shown');
  };

  // --- The page as a file
  let isImporting = $state(false);
  let isResetting = $state(false);
  async function save(): Promise<void> {
    try {
      const url = URL.createObjectURL(await exportHome());
      const link = Object.assign(document.createElement('a'), { href: url, download: 'autoland-page.json' });
      link.click();
      setTimeout(() => URL.revokeObjectURL(url), 10_000);
    } catch (e) {
      pushToast({ title: 'The page could not be saved', description: errorMessage(e), tone: 'danger' });
    }
  }
  async function load(e: Event): Promise<void> {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    isImporting = true;
    try {
      await importHome(file);
      pushToast({ title: 'Page loaded from the file', description: 'Undo brings the old one back.', tone: 'success' });
    } catch (err) {
      pushToast({ title: 'The file could not be used', description: errorMessage(err), tone: 'danger' });
    } finally {
      isImporting = false;
    }
  }
</script>

{#snippet choice(label: string, choices: { value: string; label: string }[], value: string, onchange: (v: string) => void)}
  <div role="group" aria-label={label}>
    <span class="u-field-label">{label}</span>
    <Segmented block items={choices} {value} {onchange} />
  </div>
{/snippet}
{#snippet tile(label: string, isOn: boolean, onclick: () => void, thumb: import('svelte').Snippet)}
  <button type="button" class="cz-tile" class:is-on={isOn} aria-pressed={isOn} {onclick}><span class="cz-thumb">{@render thumb()}</span><span class="cz-name">{label}</span></button>
{/snippet}

<Drawer title="Customize" description="Only you see this, on every device you sign in on." bind:open size="md" modal={false} phone="bottom">
  <div class="cz">
    <div class="cz-tabs"><Tabs items={TABS} bind:value={tab} /></div>

    <Swap key={tab}>
    {#if tab === 'banner' || tab === 'ground'}
      <p class="cz-note">{tab === 'ground' ? 'Behind everything on the page, from edge to edge.' : h.size === 'none' ? 'The header is off, so the banner is not shown. Turn it on under Header.' : 'Behind the greeting at the top.'}</p>
      {@render choice('Show', [{ value: 'photo', label: 'Photo' }, { value: 'custom', label: 'My picture' }, { value: 'art', label: 'Drawing' }, { value: 'color', label: 'Color' }, { value: 'none', label: 'Nothing' }], b.source, (v) => setB({ source: v as Background['source'] }))}

      <Swap key={b.source}>
      {#if b.source === 'photo'}
        <div class="cz-tiles is-four">
          {#each PHOTOS as p (p)}
            {#snippet thumb()}<img src="/images/{p}-sm.jpg" alt="" />{/snippet}
            {@render tile(PHOTO_NAMES[p], !b.daily && b.photo === p, () => setB({ photo: p, daily: false }), thumb)}
          {/each}
        </div>
        <Switch label="Another photo every day" checked={b.daily} onchange={(v) => setB({ daily: v })} />
      {:else if b.source === 'custom'}
        {#if b.picture}
          <div class="cz-own"><img src={pictureUrl(b.picture)} alt="Your background" referrerpolicy="no-referrer" /><Button size="sm" onclick={() => setB({ picture: null })}>Remove</Button></div>
        {/if}
        <FileDrop title={isUploading ? 'One moment' : 'Drop a picture here or'} hint="JPEG, PNG or WebP. Large ones are made smaller." multiple={false} accept="image/*" onfiles={(files) => void pickPicture(files)} />
        <Input label="Or its address" placeholder="https://" error={problem ?? undefined} value={b.picture?.startsWith('http') ? b.picture : ''} onchange={(e) => setAddress(e.currentTarget.value)} />
      {:else if b.source === 'art'}
        <div class="cz-tiles is-four">
          {#each ARTS as a (a.id)}
            {#snippet thumb()}<AsciiLayer variant={a.id as AsciiStyleId} cell={8} strength={0.7} speed={0} />{/snippet}
            {@render tile(a.label, !b.daily && b.art === a.id, () => setB({ art: a.id, daily: false }), thumb)}
          {/each}
        </div>
        <Switch label="Another drawing every day" checked={b.daily} onchange={(v) => setB({ daily: v })} />
        <Slider label="Strength" min={5} max={100} step={5} unit="%" value={b.strength} onchange={(v) => setB({ strength: v })} />
        <Slider label="Size of the characters" min={8} max={28} unit="px" value={b.cell} onchange={(v) => setB({ cell: v })} />
        <Slider label="Movement" min={0} max={200} step={10} format={(v) => (v === 0 ? 'Still' : `${v} %`)} value={b.speed} onchange={(v) => setB({ speed: v })} />
        <Switch label="React to the pointer" checked={b.follows} onchange={(v) => setB({ follows: v })} />
        <Switch label="Own color" checked={b.ink !== null} onchange={(v) => setB({ ink: v ? FIRST_INK : null })} />
        <Reveal when={b.ink}><ColorPicker label="Color of the drawing" value={b.ink ?? FIRST_INK} onchange={(v) => setB({ ink: v })} /></Reveal>
      {:else if b.source === 'color'}
        <ColorPicker label="Color" value={b.colors[0]} onchange={(v) => setB({ colors: [v, b.colors[1]] })} />
        <Switch label="Blend into a second color" checked={b.colors[1] !== null} onchange={(v) => setB({ colors: [b.colors[0], v ? SECOND_COLOR : null] })} />
        <Reveal when={b.colors[1]}><ColorPicker label="Second color" value={b.colors[1] ?? SECOND_COLOR} onchange={(v) => setB({ colors: [b.colors[0], v] })} /></Reveal>
      {/if}

      {#if b.source !== 'none'}
        {#if b.source === 'photo' || b.source === 'custom'}
          {@render choice('Part of the picture', [{ value: 'top', label: 'Top' }, { value: 'center', label: 'Middle' }, { value: 'bottom', label: 'Bottom' }], b.position, (v) => setB({ position: v as Background['position'] }))}
          <Slider label="Blur" min={0} max={40} unit="px" value={b.blur} onchange={(v) => setB({ blur: v })} />
        {/if}
        {#if b.source !== 'art'}
          <div>
            <Slider label="Dim" min={0} max={90} step={5} unit="%" value={b.dim} onchange={(v) => setB({ dim: v })} />
            <p class="cz-note">Bright pictures are dimmed a little more on their own, so the text stays readable.</p>
          </div>
        {/if}
      {/if}
      </Swap>
    {:else if tab === 'header'}
      {@render choice('Height', [{ value: 'large', label: 'Tall' }, { value: 'medium', label: 'Medium' }, { value: 'small', label: 'One line' }, { value: 'none', label: 'Off' }], h.size, (v) => setH({ size: v as Header['size'] }))}
      <Swap key={h.size === 'none'}>
      {#if h.size === 'none'}
        <p class="cz-note">Only the buttons stay. The widgets have a greeting, a clock and a search for the web to put anywhere, and the / key opens the search for apps.</p>
      {:else}
      <Reveal when={h.size !== 'small'}>{@render choice('Text', [{ value: 'center', label: 'Centered' }, { value: 'start', label: 'Left' }], h.align, (v) => setH({ align: v as Header['align'] }))}</Reveal>
      <Switch label="Greet me" description="Otherwise the name of the page stands there." checked={h.greets} onchange={(v) => setH({ greets: v })} />
      <Reveal when={h.greets}><Input label="Own greeting" optional maxlength={80} placeholder={'{greeting}, {name}'} hint={'{greeting} is the time of day, {name} is your name.'} value={h.text} oninput={(e) => setH({ text: e.currentTarget.value })} /></Reveal>
      {@render choice('Clock', [{ value: 'none', label: 'None' }, { value: 'line', label: 'Small' }, { value: 'large', label: 'Large' }], h.clock, (v) => setH({ clock: v as Header['clock'] }))}
      <Switch label="Date" checked={h.date} onchange={(v) => setH({ date: v })} />
      <Switch label="Search" description="Without it, the / key still opens the search." checked={h.search} onchange={(v) => setH({ search: v })} />
      <Switch label="Whether all apps are working" checked={h.status} onchange={(v) => setH({ status: v })} />
      {/if}
      </Swap>
    {:else if tab === 'page'}
      <div role="group" aria-label="Theme"><span class="u-field-label">Theme</span><ThemePicker /></div>
      {@render choice('Width', [{ value: 'normal', label: 'Normal' }, { value: 'wide', label: 'Wide' }, { value: 'full', label: 'Full' }], home.width, (v) => change({ width: v as typeof home.width }))}
      {@render choice('Space between things', [{ value: 'normal', label: 'Normal' }, { value: 'dense', label: 'Tight' }], home.spacing, (v) => change({ spacing: v as typeof home.spacing }))}
      {@render choice('Apps as', VIEWS, home.view ?? usualView, (v) => change({ view: v as AppView }))}
      {@render choice('Cards', [{ value: 'outline', label: 'Line' }, { value: 'filled', label: 'Filled' }, { value: 'glass', label: 'See through' }, { value: 'plain', label: 'None' }], home.surface, (v) => change({ surface: v as Surface }))}
      <Switch label="Keep empty space" description="What you arrange stays exactly there. Otherwise everything moves up to close gaps." checked={home.keepsGaps} onchange={(v) => change({ keepsGaps: v })} />
      <Switch label="Drawing at the foot of the page" checked={home.hasGround} onchange={(v) => change({ hasGround: v })} />
      <Switch label="Open apps in a new tab" checked={home.openIn === 'new'} onchange={(v) => change({ openIn: v ? 'new' : 'same' })} />
      <div class="cz-file">
        <span class="u-field-label">This page as a file</span>
        <p class="cz-note">Keep a copy, or take the page to another account.</p>
        <div class="cz-line">
          <Button icon="download" onclick={() => void save()}>Save to a file</Button>
          <label class="cz-pick u-btn u-btn-secondary" class:is-busy={isImporting}><Icon name="upload" size={16} />Load a file<input type="file" accept="application/json,.json" disabled={isImporting} onchange={(e) => void load(e)} /></label>
          <Button variant="ghost" onclick={() => (isResetting = true)}>Reset the look</Button>
        </div>
      </div>
    {:else if tab === 'sections'}
      <div class="cz-line"><Button icon="grid" onclick={onarrange}>Arrange on the page</Button><Button icon="plus" onclick={addSection}>Add a section</Button></div>
      <div>
        {#each inOrder as s (s.id)}
          {@const list = bySection.get(s.id) ?? []}
          <div class="cz-section" class:is-open={opened === s.id}>
            <div class="cz-row">
              <button type="button" class="cz-open" aria-expanded={opened === s.id} onclick={() => (opened = opened === s.id ? null : s.id)}>
                <span><strong class:is-off={!s.isShown}>{sectionTitle(s)}</strong><span>{hintOf(s)}</span></span>
                <Icon name={opened === s.id ? 'chevron-up' : 'chevron-down'} size={16} />
              </button>
              <Switch hideLabel label="Show {sectionTitle(s)}" checked={s.isShown} onchange={(v) => setS(s.id, { isShown: v })} />
            </div>
            {#if opened === s.id}
              <div class="cz-more" transition:reveal>
                <Input label="Name" maxlength={60} placeholder={sectionTitle({ ...s, title: '' })} value={s.title} oninput={(e) => setS(s.id, { title: e.currentTarget.value })} />
                <Slider label="Width" min={3} max={COLUMNS} format={(v) => (v === COLUMNS ? 'Full' : `${v} of ${COLUMNS}`)} value={s.w} onchange={(v) => setS(s.id, { w: v, x: Math.min(s.x ?? 0, COLUMNS - v) })} />
                {#if s.kind !== 'guides'}
                  <Select label="Apps as" options={[{ value: '', label: 'As usual' }, ...VIEWS]} value={s.view} onchange={(v) => setS(s.id, { view: v as Section['view'] })} />
                {/if}
                {#if list.length > 1}
                  <div>
                    <span class="u-field-label">Order of the apps</span>
                    <SortList label="Apps in {sectionTitle(s)}" items={list} key={(x) => x.id} name={(x) => x.app.name} onmove={(from, to) => sortApps(s.id, from, to)}>
                      {#snippet row(x)}<div class="cz-app"><AppLogo app={x.app} size={30} /><span>{x.app.name}</span></div>{/snippet}
                    </SortList>
                  </div>
                {/if}
                {#if isOwnSection(s)}<Button variant="ghost" icon="trash" onclick={() => change({ sections: home.sections.filter((x) => x.id !== s.id) })}>Remove this section</Button>{/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
      <p class="cz-note">Under Apps you choose which app stands in which section.</p>
    {:else}
      <p class="cz-note">A hidden app is still found by the search.</p>
      <ul class="cz-apps">
        {#each items as x (x.app.id)}
          {@const isAdmin = x.purpose.kind === 'admin'}
          <li>
            <AppLogo app={x.app} size={30} />
            <span class="cz-app-name" class:is-off={home.hidden.includes(x.app.id)}>{x.app.name}</span>
            {#if isAdmin}<span class="cz-note">Admin tools</span>{:else}<span class="cz-where"><Select aria-label="Section of {x.app.name}" options={home.sections.filter((s) => s.kind === 'apps').map((s) => ({ value: s.id, label: sectionTitle(s) }))} value={sectionOf(x.app.id)} onchange={(v) => moveApp(x.app.id, v)} /></span>{/if}
            <Switch hideLabel label="Show {x.app.name}" checked={!home.hidden.includes(x.app.id)} onchange={(v) => setShown(x.app.id, v)} />
          </li>
        {/each}
      </ul>
    {/if}
    </Swap>
  </div>
  {#snippet footer()}
    <div class="cz-foot">
      <Button variant="ghost" icon="undo" disabled={!history.canUndo} onclick={undo}>Undo</Button>
      <Button variant="ghost" disabled={!history.canRedo} onclick={redo}>Redo</Button>
    </div>
    <Button variant="primary" onclick={() => (open = false)}>Done</Button>
  {/snippet}
</Drawer>

<ConfirmDialog
  open={isResetting}
  title="Reset the look?"
  description="Background, header, layout and sections go back to how they were at the start. Widgets, favorites and sections of your own stay."
  confirmLabel="Reset"
  onclose={() => (isResetting = false)}
  onconfirm={() => {
    resetLook();
    isResetting = false;
  }}
/>

<style>
  .cz { display: flex; flex-direction: column; gap: var(--space-5); }
  .cz-tabs { position: sticky; top: calc(-1 * var(--space-6)); z-index: 3; margin: calc(-1 * var(--space-6)) calc(1px - var(--space-6)) 0; padding: var(--space-2) calc(var(--space-6) - 1px) 0; background: var(--bg-100); }

  .cz .u-field-label { display: block; margin-bottom: var(--space-2); }
  .cz :global(.u-themes) { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .cz-tiles { display: grid; gap: var(--space-3) var(--space-2); }
  .cz-tiles.is-four { grid-template-columns: repeat(4, minmax(0, 1fr)); }
  .cz-tile { display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; padding: 0; border: 0; background: none; color: var(--ink-muted); font: inherit; font-size: 13px; line-height: 18px; text-align: left; cursor: pointer; }
  .cz-tile:hover, .cz-tile.is-on { color: var(--ink); }
  .cz-thumb { position: relative; height: 64px; border-radius: var(--radius-md); background: var(--bg-000); overflow: hidden; }
  .cz-thumb::after { content: ''; position: absolute; inset: 0; border-radius: inherit; box-shadow: inset 0 0 0 1px var(--line); }
  .cz-tile.is-on .cz-thumb::after { box-shadow: inset 0 0 0 2px var(--ink); }
  .cz-tile:focus-visible { outline: none; }
  .cz-tile:focus-visible .cz-thumb { outline: 2px solid var(--focus); outline-offset: 2px; }
  .cz-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .cz-own { display: flex; align-items: center; gap: var(--space-3); }
  .cz-own img { flex: none; width: 144px; height: 80px; border-radius: var(--radius-md); }
  .cz-note { margin: 0; font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .cz-line { display: flex; flex-wrap: wrap; gap: var(--space-2); }
  .cz-file { display: flex; flex-direction: column; gap: var(--space-2); padding-top: var(--space-5); border-top: 1px solid var(--line); }
  .cz .cz-file .u-field-label { margin: 0; }
  .cz-pick { position: relative; cursor: pointer; }
  .cz-pick input { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  .cz-pick:focus-within { outline: 2px solid var(--focus); outline-offset: 2px; }
  .cz-pick.is-busy { opacity: 0.6; }

  .cz-section { border-bottom: 1px solid var(--line); }
  .cz-row { display: flex; align-items: center; gap: var(--space-3); }
  .cz-open { flex: 1; display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); min-width: 0; min-height: 52px; padding: 0 var(--space-1); border: 0; border-radius: var(--radius-sm); background: none; color: var(--ink); font: inherit; font-size: 14px; line-height: 20px; text-align: left; cursor: pointer; }
  .cz-open:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .cz-open > span { display: flex; flex-direction: column; min-width: 0; }
  .cz-open strong { font-weight: 500; }
  .cz-open span span { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .is-off { color: var(--ink-muted); }
  .cz-more { display: flex; flex-direction: column; align-items: stretch; gap: var(--space-4); padding: var(--space-2) 0 var(--space-5) var(--space-1); }
  .cz-more > :global(.u-btn) { align-self: flex-start; }
  .cz-app { display: flex; align-items: center; gap: var(--space-3); min-height: 44px; font-size: 14px; }
  .cz-apps { list-style: none; margin: 0; padding: 0; }
  .cz-apps li { display: flex; align-items: center; gap: var(--space-3); min-height: 52px; }
  .cz-apps li + li { border-top: 1px solid var(--line); }
  .cz-app-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; }
  .cz-where { flex: none; width: 176px; }
  @media (max-width: 480px) { .cz-where { width: 136px; } .cz-tiles.is-four { grid-template-columns: repeat(3, minmax(0, 1fr)); } }
  .cz-foot { display: flex; gap: var(--space-1); margin-right: auto; margin-left: calc(-1 * var(--space-3)); }
</style>
