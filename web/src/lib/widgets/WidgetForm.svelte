<script lang="ts">
  import { Button, Checkbox, ColorPicker, Combobox, DatePicker, FileDrop, Icon, Input, Segmented, Select, Slider, Switch, errorMessage, Reveal, Swap, reveal } from '@aelytud/kronos-ui';
  import AppLogo from '$lib/components/AppLogo.svelte';
  import SortList from '$lib/components/SortList.svelte';
  import { portalApi } from '$lib/api/portal.js';
  import { ARTS } from '$lib/constellation.js';
  import { FIRST_INK, moveItem } from '$lib/home.js';
  import { keepPicture, pictureUrl } from '$lib/state/home.svelte.js';
  import type { Place, PortalApp } from '$lib/types/portal.js';
  import { ENGINES, flag, isoDay, list, num, parseDay, str, styleOf, typeOf, webAddress, type DayItem, type LinkItem, type WidgetKind } from './catalog.js';

  interface Props {
    kind: WidgetKind;
    title: string;
    config: Record<string, unknown>;
    apps: PortalApp[];
    onstyle: (style: string) => void;
  }
  let { kind, title = $bindable(), config = $bindable(), apps, onstyle }: Props = $props();

  const type = $derived(typeOf(kind));
  const look = $derived(styleOf({ kind, config })?.value ?? '');
  const set = (patch: Record<string, unknown>) => (config = { ...config, ...patch });
  let problem = $state<string | null>(null);

  // --- Weather
  let query = $state('');
  let places = $state.raw<Place[] | null>(null);
  const place = $derived((config.place ?? null) as Place | null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => () => clearTimeout(timer));
  function findPlaces(): void {
    clearTimeout(timer);
    const q = query.trim();
    if (q.length < 2) {
      places = null;
      return;
    }
    timer = setTimeout(async () => {
      try {
        const found = await portalApi.getPlaces(q);
        if (q === query.trim()) places = found;
        problem = null;
      } catch (e) {
        problem = errorMessage(e);
      }
    }, 300);
  }
  const nameOf = (p: Place) => [p.name, p.region, p.country].filter(Boolean).join(', ');

  // --- Clock
  /** "America/New_York" is easier to find as "New York, America". */
  const zoneName = (z: string) => z.replaceAll('_', ' ').split('/').reverse().join(', ');
  const zones = typeof Intl.supportedValuesOf === 'function' ? Intl.supportedValuesOf('timeZone').map((z) => ({ value: z, label: zoneName(z) })) : [];
  const chosenZones = $derived(list<string>(config, 'zones'));
  let zoneDraft = $state<string | null>(null);

  // --- Lists that grow by the row; an empty one offers its first row
  const links = $derived.by(() => {
    const own = list<LinkItem>(config, 'links');
    return own.length ? own : [{ title: '', url: '' }];
  });
  const setLink = (i: number, patch: Partial<LinkItem>) => set({ links: links.map((l, j) => (j === i ? { ...l, ...patch } : l)) });
  const days = $derived.by(() => {
    const own = list<DayItem>(config, 'days');
    return own.length ? own : [{ name: '', date: '' }];
  });
  const setDay = (i: number, patch: Partial<DayItem>) => set({ days: days.map((d, j) => (j === i ? { ...d, ...patch } : d)) });
  const feeds = $derived.by(() => {
    const own = list<string>(config, 'urls');
    return own.length ? own : [''];
  });
  const MAX_FEEDS = 5;

  // --- Apps
  const picked = $derived(list<string>(config, 'apps'));
  const pickedApps = $derived(picked.map((id) => apps.find((a) => a.id === id)).filter((a): a is PortalApp => a !== undefined));

  let isUploading = $state(false);
  async function pickPicture(files: File[]): Promise<void> {
    if (!files[0]) return;
    isUploading = true;
    problem = null;
    try {
      set({ image: await keepPicture(files[0], 1600) });
    } catch (e) {
      problem = errorMessage(e);
    } finally {
      isUploading = false;
    }
  }
  const image = $derived(str(config, 'image'));
  const wrong = (url: string) => (url && !webAddress(url) ? 'This is no web address' : undefined);
</script>

{#snippet choice(label: string, items: { value: string; label: string }[], value: string, onchange: (v: string) => void)}
  <div role="group" aria-label={label}>
    <span class="u-field-label">{label}</span>
    {#if items.length > 4}<Select options={items} {value} {onchange} aria-label={label} />{:else}<Segmented block {items} {value} {onchange} />{/if}
  </div>
{/snippet}
{#snippet remove(label: string, onclick: () => void)}
  <button type="button" class="wf-x" aria-label={label} title={label} {onclick}><Icon name="x" size={16} /></button>
{/snippet}

{#if type && type.styles.length > 1}
  {@render choice('Look', type.styles, look, onstyle)}
{/if}

<Swap key={look}>
{#if kind === 'clock'}
  {#if look === 'zones'}
    <div>
      <Combobox label="Add a place" placeholder="Search for a city" options={zones.filter((z) => !chosenZones.includes(z.value))} bind:value={zoneDraft} onchange={(v) => {
        if (v) set({ zones: [...chosenZones, v] });
        queueMicrotask(() => (zoneDraft = null));
      }} />
      <SortList label="Places" items={chosenZones} key={(z) => z} name={(z) => z} onmove={(from, to) => set({ zones: moveItem(chosenZones, from, to) })}>
        {#snippet row(z)}<div class="wf-row"><span>{zoneName(z)}</span>{@render remove(`Remove ${z}`, () => set({ zones: chosenZones.filter((x) => x !== z) }))}</div>{/snippet}
      </SortList>
    </div>
  {:else}
    <Combobox label="Time zone" options={[{ value: '', label: 'Where I am' }, ...zones]} value={str(config, 'zone')} onchange={(v) => set({ zone: v ?? '' })} />
    <Input label="Name of the place" optional maxlength={40} placeholder={str(config, 'zone') ? undefined : 'Home'} value={str(config, 'name')} oninput={(e) => set({ name: e.currentTarget.value })} />
    <Switch label="Show the date" checked={flag(config, 'date', true)} onchange={(v) => set({ date: v })} />
    <Switch label="Show seconds" checked={flag(config, 'seconds')} onchange={(v) => set({ seconds: v })} />
  {/if}
  {#if look === 'hands'}
    <Switch label="Show numbers" checked={flag(config, 'numbers')} onchange={(v) => set({ numbers: v })} />
  {:else}
    {@render choice('Hours', [{ value: '', label: 'As usual' }, { value: '24', label: '24 hours' }, { value: '12', label: '12 hours' }], str(config, 'hours'), (v) => set({ hours: v }))}
  {/if}
{:else if kind === 'weather'}
  <div>
    <Input label="Town" icon="search" placeholder={place ? 'Search for another town' : 'Search for a town'} bind:value={query} oninput={findPlaces} hint={place && !places ? nameOf(place) : undefined} />
    {#if places}
      <ul class="wf-places" transition:reveal>
        {#each places as p (`${p.lat}:${p.lon}`)}
          <li><button type="button" onclick={() => { set({ place: p }); query = ''; places = null; }}><span>{p.name}</span><em>{[p.region, p.country].filter(Boolean).join(', ')}</em></button></li>
        {:else}
          <li class="wf-note">No town with that name.</li>
        {/each}
      </ul>
    {/if}
  </div>
  {@render choice('Unit', [{ value: 'c', label: 'Celsius' }, { value: 'f', label: 'Fahrenheit' }], str(config, 'unit', 'c'), (v) => set({ unit: v }))}
  <Switch label="Show wind, humidity and sunset" description="When the widget is tall enough." checked={flag(config, 'details')} onchange={(v) => set({ details: v })} />
{:else if kind === 'countdown'}
  {#if look === 'list'}
    <div class="wf-rows">
      {#each days as d, i (i)}
        <div class="wf-day">
          <Input label="What for" value={d.name} maxlength={80} placeholder="Birthday" oninput={(e) => setDay(i, { name: e.currentTarget.value })} />
          {@render remove(`Remove ${d.name || 'day'}`, () => set({ days: days.filter((_, j) => j !== i) }))}
          <DatePicker label="Day" value={parseDay(d.date)} onchange={(v) => setDay(i, { date: isoDay(v) })} />
          <Checkbox label="Every year" checked={d.yearly === true} onchange={(v) => setDay(i, { yearly: v })} />
        </div>
      {/each}
      <Button size="sm" icon="plus" onclick={() => set({ days: [...days, { name: '', date: '' }] })}>Add a day</Button>
    </div>
  {:else}
    <Input label="What for" placeholder="Summer holidays" maxlength={80} value={str(config, 'name')} oninput={(e) => set({ name: e.currentTarget.value })} />
    <DatePicker label="Day" value={parseDay(str(config, 'date'))} onchange={(d) => set({ date: isoDay(d) })} />
    <Switch label="Every year" checked={flag(config, 'yearly')} onchange={(v) => set({ yearly: v })} />
  {/if}
{:else if kind === 'search'}
  <Select label="Search with" options={[...Object.entries(ENGINES).map(([value, e]) => ({ value, label: e.label })), { value: 'own', label: 'Another one' }]} value={str(config, 'engine', 'duckduckgo')} onchange={(v) => set({ engine: v })} />
  <Reveal when={str(config, 'engine') === 'own'}>
    <Input label="Its address" placeholder="https://search.example.com/?q=%s" hint="%s stands for what you search." error={wrong(str(config, 'address'))} value={str(config, 'address')} oninput={(e) => set({ address: e.currentTarget.value })} />
  </Reveal>
{:else if kind === 'app'}
  <Combobox label="App" placeholder="Choose an app" options={apps.map((a) => ({ value: a.id, label: a.name }))} value={str(config, 'app') || null} onchange={(v) => set({ app: v ?? '' })} />
{:else if kind === 'apps'}
  {@render choice('Which apps', [{ value: 'favorites', label: 'Favorites' }, { value: 'recent', label: 'Recent' }, { value: 'chosen', label: 'My choice' }], str(config, 'source', 'favorites'), (v) => set({ source: v }))}
  <Reveal when={str(config, 'source') === 'chosen'}>
    <div>
      <Combobox label="Add an app" placeholder="Search for an app" options={apps.filter((a) => !picked.includes(a.id)).map((a) => ({ value: a.id, label: a.name }))} bind:value={zoneDraft} onchange={(v) => {
        if (v) set({ apps: [...picked, v] });
        queueMicrotask(() => (zoneDraft = null));
      }} />
      <SortList label="Apps" items={pickedApps} key={(a) => a.id} name={(a) => a.name} onmove={(from, to) => set({ apps: moveItem(pickedApps, from, to).map((a) => a.id) })}>
        {#snippet row(a)}<div class="wf-row"><AppLogo app={a} size={30} /><span>{a.name}</span>{@render remove(`Remove ${a.name}`, () => set({ apps: picked.filter((id) => id !== a.id) }))}</div>{/snippet}
      </SortList>
    </div>
  </Reveal>
  {#if look === 'icons'}<Switch label="Show names" checked={flag(config, 'names', true)} onchange={(v) => set({ names: v })} />{/if}
{:else if kind === 'links'}
  <div class="wf-rows">
    {#each links as l, i (i)}
      <div class="wf-link">
        <Input aria-label="Name" placeholder="Name" maxlength={80} value={l.title} oninput={(e) => setLink(i, { title: e.currentTarget.value })} />
        <Input aria-label="Address" placeholder="example.com" error={wrong(l.url)} value={l.url} oninput={(e) => setLink(i, { url: e.currentTarget.value })} />
        {@render remove(`Remove ${l.title || 'link'}`, () => set({ links: links.filter((_, j) => j !== i) }))}
      </div>
    {/each}
    <Button size="sm" icon="plus" onclick={() => set({ links: [...links, { title: '', url: '' }] })}>Add a link</Button>
  </div>
  {#if look === 'icons'}<Switch label="Show names" checked={flag(config, 'names', true)} onchange={(v) => set({ names: v })} />{/if}
{:else if kind === 'status'}
  {#if look === 'list'}<Switch label="Show how fast they answer" checked={flag(config, 'speed', true)} onchange={(v) => set({ speed: v })} />{/if}
  {#if look === 'icons'}<Switch label="Show names" checked={flag(config, 'names', true)} onchange={(v) => set({ names: v })} />{/if}
{:else if kind === 'feed'}
  <div class="wf-rows">
    <span class="u-field-label">Feeds</span>
    {#each feeds as url, i (i)}
      <div class="wf-feed">
        <Input aria-label="Address of a feed" placeholder="https://example.com/feed.xml" error={wrong(url)} value={url} onchange={(e) => set({ urls: feeds.map((u, j) => (j === i ? e.currentTarget.value : u)) })} />
        {@render remove('Remove feed', () => set({ urls: feeds.filter((_, j) => j !== i) }))}
      </div>
    {/each}
    <p class="wf-note">RSS, Atom or JSON. Many sites link it at the bottom of the page.</p>
    {#if feeds.length < MAX_FEEDS}<Button size="sm" icon="plus" onclick={() => set({ urls: [...feeds, ''] })}>Add another feed</Button>{/if}
  </div>
  <Slider label="Articles" min={3} max={30} value={num(config, 'count', 15)} onchange={(v) => set({ count: v })} />
{:else if kind === 'halcyon' && look === 'list'}
  <Switch label="Show the address to join" checked={flag(config, 'address', true)} onchange={(v) => set({ address: v })} />
  <Switch label="Only servers that are running" checked={flag(config, 'onlyRunning')} onchange={(v) => set({ onlyRunning: v })} />
{:else if kind === 'keto' && look === 'list'}
  <Switch label="Show stopped workspaces too" checked={flag(config, 'stopped')} onchange={(v) => set({ stopped: v })} />
{:else if kind === 'keto' && look === 'start'}
  <Select label="Offer" options={[{ value: 'all', label: 'Everything' }, { value: 'games', label: 'Only games' }, { value: 'tools', label: 'Everything but games' }]} value={str(config, 'offer', 'all')} onchange={(v) => set({ offer: v })} />
{:else if kind === 'greeting'}
  <Input label="Own greeting" optional maxlength={80} placeholder={'{greeting}, {name}'} hint={'{greeting} is the time of day, {name} is your name.'} value={str(config, 'text')} oninput={(e) => set({ text: e.currentTarget.value })} />
  <Switch label="Show the date" checked={flag(config, 'date', true)} onchange={(v) => set({ date: v })} />
  <Switch label="Show the time" checked={flag(config, 'clock')} onchange={(v) => set({ clock: v })} />
{:else if kind === 'heading'}
  <Input label="Text" placeholder="Heading" maxlength={80} value={str(config, 'text')} oninput={(e) => set({ text: e.currentTarget.value })} />
{:else if kind === 'timer'}
  <Slider label="Length" min={1} max={120} unit=" min" value={num(config, 'minutes', 25)} onchange={(v) => set({ minutes: v, endsAt: 0, left: 0 })} />
  <Switch label="Play a sound at the end" checked={flag(config, 'sound', true)} onchange={(v) => set({ sound: v })} />
{:else if kind === 'drawing'}
  <Select label="Drawing" options={ARTS.map((a) => ({ value: a.id, label: a.label }))} value={ARTS.some((a) => a.id === config.art) ? str(config, 'art') : 'contours'} onchange={(v) => set({ art: v })} />
  <Slider label="Strength" min={5} max={100} step={5} unit="%" value={num(config, 'strength', 60)} onchange={(v) => set({ strength: v })} />
  <Slider label="Size of the characters" min={8} max={28} unit="px" value={num(config, 'cell', 12)} onchange={(v) => set({ cell: v })} />
  <Slider label="Movement" min={0} max={200} step={10} format={(v) => (v === 0 ? 'Still' : `${v} %`)} value={num(config, 'speed', 100)} onchange={(v) => set({ speed: v })} />
  <Switch label="React to the pointer" checked={flag(config, 'follows', true)} onchange={(v) => set({ follows: v })} />
  <Switch label="Own color" checked={str(config, 'ink') !== ''} onchange={(v) => set({ ink: v ? FIRST_INK : '' })} />
  <Reveal when={str(config, 'ink')}><ColorPicker label="Color of the drawing" value={str(config, 'ink') || FIRST_INK} onchange={(v) => set({ ink: v })} /></Reveal>
{:else if kind === 'todo'}
  <Switch label="Hide what is done" checked={flag(config, 'hideDone')} onchange={(v) => set({ hideDone: v })} />
{:else if kind === 'picture'}
  <FileDrop label="Picture" title={isUploading ? 'One moment' : 'Drop a picture here or'} hint="JPEG, PNG or WebP" multiple={false} accept="image/*" onfiles={(files) => void pickPicture(files)} />
  <Input label="Or its address" placeholder="https://" value={image.startsWith('http') ? image : ''} error={image.startsWith('http') || !image || pictureUrl(image)?.startsWith('/') ? undefined : 'The address has to begin with https://'} onchange={(e) => set({ image: e.currentTarget.value.trim() })} />
  <Input label="Opens this page" optional placeholder="https://" error={wrong(str(config, 'link'))} value={str(config, 'link')} oninput={(e) => set({ link: e.currentTarget.value })} />
{:else if kind === 'page'}
  <Input label="Address of the page" placeholder="https://" hint="Many sites do not let themselves be shown inside another page. Those stay empty." error={wrong(str(config, 'url'))} value={str(config, 'url')} onchange={(e) => set({ url: e.currentTarget.value })} />
  <Slider label="Zoom" min={50} max={200} step={10} unit="%" value={num(config, 'zoom', 100)} onchange={(v) => set({ zoom: v })} />
  <Select label="Load again" options={[{ value: '0', label: 'Never' }, { value: '1', label: 'Every minute' }, { value: '5', label: 'Every 5 minutes' }, { value: '30', label: 'Every 30 minutes' }]} value={String(num(config, 'reload', 0))} onchange={(v) => set({ reload: Number(v) })} />
{/if}
</Swap>
{#if problem}<p class="wf-problem" role="alert" transition:reveal>{problem}</p>{/if}

{#if kind !== 'greeting' && kind !== 'heading' && kind !== 'drawing'}<Input label="Title" optional placeholder={type?.hasTitle ? type.label : undefined} maxlength={80} disabled={flag(config, 'hideTitle')} bind:value={title} />{/if}
{#if type?.hasTitle}<Switch label="Show the title" checked={!flag(config, 'hideTitle')} onchange={(v) => set({ hideTitle: !v })} />{/if}
{@render choice('Frame', [{ value: '', label: 'Like the rest of the page' }, { value: 'outline', label: 'Line' }, { value: 'filled', label: 'Filled' }, { value: 'glass', label: 'See through' }, { value: 'plain', label: 'None' }], str(config, 'frame'), (v) => set({ frame: v }))}

<style>
  .u-field-label { display: block; margin-bottom: var(--space-2); }
  .wf-places { list-style: none; margin: var(--space-1) 0 0; padding: 0; }
  .wf-places button { display: flex; align-items: baseline; justify-content: space-between; gap: var(--space-3); width: 100%; padding: var(--space-2) var(--space-3); border: 0; border-radius: var(--radius-md); background: none; color: var(--ink); font: inherit; font-size: 14px; text-align: left; cursor: pointer; }
  .wf-places button:hover { background: var(--hover); }
  .wf-places button:focus-visible, .wf-x:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .wf-places em, .wf-note { margin: 0; font-size: 13px; line-height: 18px; font-style: normal; color: var(--ink-muted); }
  .wf-places .wf-note { padding: var(--space-2) var(--space-3); }
  .wf-rows { display: flex; flex-direction: column; align-items: flex-start; gap: var(--space-2); }
  .wf-rows .u-field-label { margin: 0; }
  .wf-link, .wf-feed, .wf-day { display: grid; align-items: start; gap: var(--space-2); width: 100%; }
  .wf-link { grid-template-columns: minmax(0, 2fr) minmax(0, 3fr) 28px; }
  .wf-feed { grid-template-columns: minmax(0, 1fr) 28px; }
  .wf-day { grid-template-columns: minmax(0, 1fr) 28px; padding-bottom: var(--space-3); border-bottom: 1px solid var(--line); }
  .wf-x { display: grid; place-items: center; width: 28px; height: 36px; padding: 0; border: 0; border-radius: var(--radius-md); background: none; color: var(--ink-muted); cursor: pointer; }
  .wf-day > :global(:nth-child(n + 3)) { grid-column: 1 / -1; }
  .wf-day .wf-x { align-self: end; }
  .wf-x:hover { color: var(--ink); }
  .wf-row { display: flex; align-items: center; gap: var(--space-3); min-height: 44px; font-size: 14px; }
  .wf-row span:not(:global(.al)) { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .wf-problem { color: var(--danger); font-size: 13px; }
</style>
