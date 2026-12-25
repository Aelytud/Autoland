<script lang="ts">
  import { BrandIconPicker, Button, Callout, ContextMenu, Dialog, EmptyState, ErrorState, Icon, RefreshButton, Skeleton, pushToast, pushUndo, registerHotkey, type MenuItem } from '@aelytud/kronos-ui';
  import { tick } from 'svelte';
  import { redirectToLogin } from '$lib/api/client.js';
  import AppItem from '$lib/components/AppItem.svelte';
  import Customize from '$lib/components/Customize.svelte';
  import Greeting from '$lib/components/Greeting.svelte';
  import Guides from '$lib/components/Guides.svelte';
  import GuidesDrawer from '$lib/components/GuidesDrawer.svelte';
  import { arrange, sectionTitle, type AppView, type Section } from '$lib/home.js';
  import { resolveBrandIcon } from '$lib/icons.js';
  import { purposeOf, purposeScore, type Purpose } from '$lib/purposes.js';
  import { change, home, refreshHome, setIcons, setPins } from '$lib/state/home.svelte.js';
  import { bootstrapPortal, getPinnedIds, getPortalError, getPortalErrorCode, getPortalState, getRecentIds, getSettings, isPinned, isPortalLoading, isPortalRefreshing, loadPortal, movePin, recordLaunch, togglePin } from '$lib/state/portal.svelte.js';
  import { session } from '$lib/state/session.svelte.js';
  import type { PortalApp } from '$lib/types/portal.js';
  import Board from '$lib/widgets/Board.svelte';
  import type { WidgetWorld } from '$lib/widgets/Widget.svelte';
  import { hostOf } from '$lib/widgets/catalog.js';

  interface Item {
    id: string;
    app: PortalApp;
    /** What it is for; `purpose` names the section. */
    p: Purpose;
    purpose: string;
  }

  const settings = $derived(getSettings());
  const portal = $derived(getPortalState());
  const error = $derived(getPortalError());
  const health = $derived(portal?.health ?? {});
  const canRead = $derived(session.isAdmin || session.can('apps.read'));
  const canRefresh = $derived(session.isAdmin || session.can('apps.refresh'));
  const canManageGuides = $derived(session.isAdmin || session.canManageAccess);

  // --- Apps ---------------------------------------------------------------------------------------
  const apps = $derived.by(() => {
    const all = (portal?.apps ?? []).toSorted((a, b) => a.sortOrder - b.sortOrder);
    // Authentik does not list its own admin page; the server names it only to admins.
    const url = settings?.portal.authentikAdminUrl;
    if (!url || all.some((a) => hostOf(a.launchUrl) === hostOf(url))) return all;
    return [...all, { id: 'authentik-admin', slug: 'authentik', source: 'bookmark', name: 'Authentik', group: 'Admin', launchUrl: url, openInNewTab: true, iconUrl: null, iconName: null, description: null, publisher: null, tags: [], badge: null, sortOrder: 9999, probeDisabled: true } satisfies PortalApp];
  });
  const items = $derived(
    apps.map((app): Item => {
      const p = purposeOf(app, resolveBrandIcon(app)?.slug);
      return { id: app.id, app, p, purpose: p.kind };
    })
  );
  const byId = $derived(new Map(items.map((x) => [x.id, x])));
  const visible = $derived(items.filter((x) => !home.hidden.includes(x.id)));
  const pinned = $derived(getPinnedIds().flatMap((id) => byId.get(id) ?? []));
  const recent = $derived(getRecentIds().flatMap((id) => byId.get(id) ?? []).filter((x) => !isPinned(x.id)));
  const guides = $derived(portal?.guides ?? []);
  const places = $derived(visible.filter((x) => x.p.put && x.purpose !== 'admin').map((x) => ({ app: x.app, purpose: x.p })));
  const groupTitles = $derived(new Map((portal?.groups ?? []).map((g) => [g.name, g.title])));

  // --- Sections -------------------------------------------------------------------------------------
  const usualView = $derived<AppView>(settings?.portal.defaultDensity === 'compact' ? 'compact' : 'cards');
  const view = $derived(home.view ?? usualView);
  const bySection = $derived(arrange(home.sections, visible));
  const MAX_RECENT = 6;
  function itemsOf(s: Section): Item[] {
    return s.kind === 'favorites' ? pinned : s.kind === 'recent' ? recent.slice(0, MAX_RECENT) : (bySection.get(s.id) ?? []);
  }
  /** Favorites are logos and admin tools are rows, so both look unlike the rest, until someone chooses. */
  const viewOf = (s: Section): AppView => s.view || (s.kind === 'admin' ? 'compact' : s.kind !== 'apps' && view === 'cards' ? 'tiles' : view);
  const hasApps = $derived(home.sections.some((s) => s.isShown && (s.kind === 'apps' || s.kind === 'admin') && itemsOf(s).length > 0));

  // --- Search ------------------------------------------------------------------------------------------
  let query = $state('');
  let cursor = $state(0);
  let searchEl = $state<HTMLInputElement | null>(null);
  /** Opened with the key although the header has no search. */
  let isSearching = $state(false);
  const q = $derived(query.trim().toLowerCase());
  const results = $derived(
    q
      ? items
          .map((x) => ({ ...x, score: purposeScore(x.app, x.p, q, groupTitles.get(x.app.group)) }))
          .filter((x) => x.score >= 0)
          .sort((a, b) => a.score - b.score || Number(a.purpose === 'admin') - Number(b.purpose === 'admin'))
      : []
  );
  const guideResults = $derived(q ? guides.filter((g) => [g.title, g.description, g.destinationName, g.badge].some((s) => s?.toLowerCase().includes(q))) : []);
  $effect(() => {
    void q;
    cursor = 0;
  });
  $effect(() => {
    document.querySelector('.pg-results .is-active')?.scrollIntoView({ block: 'nearest' });
    void cursor;
  });
  async function startSearch(): Promise<void> {
    if (!home.header.search) isSearching = true;
    await tick();
    searchEl?.focus();
  }
  function onSearchKey(e: KeyboardEvent): void {
    const n = results.length;
    if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && n) cursor = (cursor + (e.key === 'ArrowDown' ? 1 : -1) + n) % n;
    else if (e.key === 'Enter' && results[cursor]) launch(results[cursor]!.app, e.ctrlKey || e.metaKey);
    else if (e.key === 'Escape') {
      if (!query) searchEl?.blur();
      query = '';
    } else return;
    e.preventDefault();
    if (e.key === 'Escape') e.stopPropagation();
  }

  // --- Opening and starring --------------------------------------------------------------------------------
  const target = $derived(home.openIn === 'new' ? '_blank' : undefined);
  const rel = $derived(target ? 'noopener noreferrer' : undefined);
  function launch(app: PortalApp, isNewTab = target !== undefined): void {
    recordLaunch(app.id);
    if (isNewTab) window.open(app.launchUrl, '_blank', 'noopener,noreferrer');
    else window.location.href = app.launchUrl;
  }
  function star(app: PortalApp): void {
    const before = [...getPinnedIds()];
    const origin = document.activeElement;
    togglePin(app.id);
    // A star that moves the app to another section takes the focus with it.
    void tick().then(() => {
      if (!origin?.isConnected && document.activeElement === document.body) document.querySelector<HTMLElement>(`[data-app="${CSS.escape(app.id)}"] a`)?.focus();
    });
    pushUndo(isPinned(app.id) ? `${app.name} added to favorites` : `${app.name} removed from favorites`, () => setPins(before));
  }

  // Favorites are sorted right on the page: drag one onto another, or Alt with the arrow keys.
  let dragged = $state<string | null>(null);
  let dropTarget = $state<string | null>(null);
  const sorting = (id: string) => ({
    draggable: true,
    'data-drop': dropTarget === id && dragged !== id ? '' : undefined,
    ondragstart(e: DragEvent) {
      dragged = id;
      e.dataTransfer!.effectAllowed = 'move';
    },
    ondragover(e: DragEvent) {
      if (!dragged) return;
      e.preventDefault();
      dropTarget = id;
    },
    ondragleave: () => (dropTarget = null),
    ondragend: () => (dragged = dropTarget = null),
    ondrop(e: DragEvent) {
      e.preventDefault();
      if (dragged) movePin(dragged, id);
      dragged = dropTarget = null;
    },
    onkeydown(e: KeyboardEvent) {
      if (!e.altKey || (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight')) return;
      e.preventDefault();
      e.stopPropagation();
      const link = e.currentTarget as HTMLElement;
      const next = pinned[pinned.findIndex((x) => x.id === id) + (e.key === 'ArrowLeft' ? -1 : 1)];
      if (next) movePin(id, next.id);
      void tick().then(() => link.focus());
    }
  });

  // --- Changing the page --------------------------------------------------------------------------------------
  let isCustomizing = $state(false);
  let isEditing = $state(false);
  let guidesOpen = $state(false);
  let board = $state<Board | null>(null);
  async function editWidgets(): Promise<void> {
    isCustomizing = false;
    query = '';
    if (home.sections.some((s) => s.kind === 'widgets' && !s.isShown)) change({ sections: home.sections.map((s) => (s.kind === 'widgets' ? { ...s, isShown: true } : s)) });
    await tick();
    if (home.widgets.length) {
      isEditing = true;
      await tick();
      document.querySelector('.pg-widgets')?.scrollIntoView({ block: 'nearest', behavior: 'smooth' });
    } else board?.add();
  }
  const world = $derived<WidgetWorld>({ apps, pins: getPinnedIds(), recent: getRecentIds(), health, hour12: settings?.widgets.clockFormat === '12h', target, onlaunch: recordLaunch });

  let iconTarget = $state<PortalApp | null>(null);
  let iconDraft = $state<string | null>(null);
  function saveIcon(): void {
    if (!iconTarget) return;
    const { [iconTarget.id]: _, ...rest } = home.icons;
    setIcons(iconDraft ? { ...rest, [iconTarget.id]: iconDraft } : rest);
    iconTarget = null;
  }

  function menuFor(el: HTMLElement): MenuItem[] {
    if (isEditing) return board?.menuFor(el) ?? [];
    const app = byId.get(el.closest<HTMLElement>('[data-app]')?.dataset.app ?? '')?.app;
    if (!app) return board?.menuFor(el) ?? [];
    return [
      { heading: app.name },
      { label: target ? 'Open in this tab' : 'Open in a new tab', onSelect: () => launch(app, !target) },
      { label: 'Copy link', onSelect: () => void navigator.clipboard?.writeText(app.launchUrl).then(() => pushToast({ title: 'Link copied' })) },
      { separator: true },
      { label: isPinned(app.id) ? 'Remove from favorites' : 'Add to favorites', onSelect: () => star(app) },
      {
        label: 'Change logo',
        onSelect: () => {
          iconTarget = app;
          iconDraft = home.icons[app.id] ?? null;
        }
      },
      {
        label: 'Hide',
        disabled: home.hidden.includes(app.id),
        onSelect: () => {
          change({ hidden: [...home.hidden, app.id] });
          pushUndo(`${app.name} is hidden`, () => change({ hidden: home.hidden.filter((id) => id !== app.id) }), 'The search still finds it.');
        }
      }
    ];
  }

  $effect(() => {
    const offs = [
      registerHotkey('/', () => void startSearch(), { label: 'Search', group: 'Navigation' }),
      registerHotkey('r', () => void loadPortal(true), { label: 'Refresh the app list', group: 'Actions', when: () => canRefresh })
    ];
    return () => offs.forEach((off) => off());
  });
  function onvisibilitychange(): void {
    if (!document.hidden && !isEditing && !isCustomizing) void refreshHome();
  }

  // --- How things are, said once ----------------------------------------------------------------------------------
  const status = $derived.by(() => {
    // Holds the line while the apps load, so the page does not move down afterwards.
    if (!portal && isPortalLoading()) return (settings?.widgets.showStatsSummary ?? true) ? { tone: 'muted', text: 'Checking your apps.' } : null;
    const watched = visible.filter((x) => !x.app.probeDisabled && health[x.id]?.state !== 'disabled');
    if (!portal?.healthEnabled || !(settings?.widgets.showStatsSummary ?? true) || !watched.length) return null;
    const names = (state: string) => watched.filter((x) => health[x.id]?.state === state).map((x) => x.app.name);
    const say = (list: string[], one: string, many: string) => (list.length > 3 ? `${list.length} apps ${many}.` : list.length ? `${new Intl.ListFormat('en').format(list)} ${list.length === 1 ? one : many}.` : '');
    const down = names('down');
    const slow = names('degraded');
    if (down.length || slow.length) return { tone: down.length ? 'danger' : 'warning', text: [say(down, 'is not working', 'are not working'), say(slow, 'is slow', 'are slow')].filter(Boolean).join(' ') };
    return watched.every((x) => health[x.id]?.state === 'up') ? { tone: 'success', text: 'All apps are working.' } : { tone: 'muted', text: 'Checking your apps.' };
  });
  const person = $derived(session.user?.displayName?.split(' ')[0] || session.user?.username || '');
</script>

<svelte:document {onvisibilitychange} />

{#snippet grid(list: Item[], look: AppView, label: string, isSortable = false)}
  <div class="pg-grid is-{look}" role="group" aria-label={label}>
    {#each list as x (x.id)}
      <AppItem app={x.app} purpose={x.p} view={look} surface={home.surface} health={health[x.id]?.state} {target} {rel} onstar={star} {...isSortable ? sorting(x.id) : {}} />
    {/each}
  </div>
{/snippet}

{#snippet search()}
  <label class="pg-search">
    <Icon name="search" size={18} />
    <input bind:this={searchEl} bind:value={query} type="search" placeholder="Search apps" aria-label="Search apps" aria-keyshortcuts="/ C" autocomplete="off" spellcheck="false" onkeydown={onSearchKey} onblur={() => { if (!query) isSearching = false; }} />
    {#if q && results.length}<span class="pg-hint">Enter opens</span>{:else if !q}<kbd class="u-kbd">/</kbd>{/if}
  </label>
{/snippet}

{#snippet tools()}
  {#if portal && !isEditing}<button type="button" class="pg-tool" aria-label="Widgets" onclick={() => void editWidgets()}><Icon name="grid" size={14} /><span>Widgets</span></button>{/if}
  <button type="button" class="pg-tool" aria-label="Customize" onclick={() => (isCustomizing = true)}><Icon name="sliders" size={14} /><span>Customize</span></button>
{/snippet}

<ContextMenu itemsFor={menuFor}>
  <div class="pg is-{home.width}" class:is-dense={home.spacing === 'dense'}>
    <Greeting header={home.header} background={home.background} {person} title={settings?.portal.title || 'Autoland'} subtitle={settings?.portal.subtitle ?? ''} greets={settings?.widgets.greetingEnabled ?? true} hour12={world.hour12} {status} search={home.header.search || isSearching ? search : undefined} {tools} />

    {#if session.user && !canRead}
      <Callout tone="warning" word="No access yet">You are signed in, but you may not see any apps. Ask an admin to add you to a group of Autoland.</Callout>
    {:else if error && !portal}
      {#if getPortalErrorCode() === 'authentik_credentials_required'}
        <ErrorState title="Sign in again to load your apps" description={error} retryLabel="Sign in" onretry={() => redirectToLogin()} />
      {:else}
        <ErrorState title="Your apps could not be loaded" description={error} onretry={() => void bootstrapPortal()} />
      {/if}
    {:else if !portal}
      {#if isPortalLoading()}
        <div class="pg-grid is-cards" aria-busy="true" aria-label="Loading your apps">{#each { length: 9 }, i (i)}<Skeleton shape="block" height={122} width="100%" />{/each}</div>
      {/if}
    {:else if q}
      {#if results.length}<div class="pg-grid is-cards pg-results" role="group" aria-label="Apps found">{#each results as x, i (x.id)}<AppItem app={x.app} purpose={x.p} view="cards" surface={home.surface} health={health[x.id]?.state} isActive={i === cursor} {target} {rel} onstar={star} />{/each}</div>{/if}
      {#if guideResults.length}
        <section><div class="pg-head"><h2>Where does it go?</h2></div><Guides guides={guideResults} {apps} surface={home.surface} {target} /></section>
      {/if}
      {#if !results.length && !guideResults.length}<EmptyState title="Nothing found for “{query.trim()}”" description="Try a plain word such as films, scan or music." />{/if}
    {:else}
      {#each home.sections.filter((s) => s.isShown) as s (s.id)}
        {@const list = itemsOf(s)}
        {#if s.kind === 'widgets'}
          {#if home.widgets.length || isEditing}
            <section class="pg-widgets" aria-label={sectionTitle(s)}>
              {#if s.title}<h2>{s.title}</h2>{/if}
              <Board bind:this={board} bind:editing={isEditing} {world} available={settings?.widgets.available ?? []} isAdmin={session.isAdmin} />
            </section>
          {:else}
            <!-- Nothing to see, but the button in the header adds the first widget through it. -->
            <div class="pg-none"><Board bind:this={board} bind:editing={isEditing} {world} available={settings?.widgets.available ?? []} isAdmin={session.isAdmin} /></div>
          {/if}
        {:else if s.kind === 'guides'}
          {#if guides.length || places.length > 1 || canManageGuides}
            <section aria-labelledby="s-{s.id}">
              <div class="pg-head"><h2 id="s-{s.id}">{sectionTitle(s)}</h2>{#if canManageGuides}<Button size="sm" variant="ghost" onclick={() => (guidesOpen = true)}>Manage</Button>{/if}</div>
              {#if guides.length || places.length > 1}<Guides {guides} places={places.length > 1 ? places : []} {apps} surface={home.surface} {target} showsGroups={canManageGuides} />
              {:else}<p class="pg-note">Tell people where shared things belong, for example the album of the family. Only admins see this hint.</p>{/if}
            </section>
          {/if}
        {:else if list.length}
          <section aria-labelledby="s-{s.id}" class:is-admin={s.kind === 'admin'}>
            <div class="pg-head"><h2 id="s-{s.id}">{sectionTitle(s)}</h2>{#if s.kind === 'admin'}<p class="pg-note">Only admins see these.</p>{/if}</div>
            {@render grid(list, viewOf(s), sectionTitle(s), s.kind === 'favorites')}
          </section>
        {:else if s.kind === 'favorites' && apps.length}
          <section aria-labelledby="s-{s.id}"><div class="pg-head"><h2 id="s-{s.id}">{sectionTitle(s)}</h2></div><p class="pg-note">Star an app to keep it here.</p></section>
        {/if}
      {/each}

      {#if !apps.length}
        <EmptyState title="No apps yet" description="Apps you may open in Authentik show up here, and links your admin adds.">
          {#snippet action()}{#if canRefresh}<RefreshButton loading={isPortalRefreshing()} onrefresh={() => loadPortal(true)}>Check again</RefreshButton>{/if}{/snippet}
        </EmptyState>
      {:else if !hasApps && !pinned.length && !isEditing}
        <EmptyState title="All apps are hidden" description="Show them again under Customize, or search for one.">
          {#snippet action()}<Button icon="sliders" onclick={() => (isCustomizing = true)}>Customize</Button>{/snippet}
        </EmptyState>
      {/if}
    {/if}
  </div>
</ContextMenu>

<Customize bind:open={isCustomizing} items={items.map((x) => ({ app: x.app, purpose: x.p }))} {usualView} oneditwidgets={() => void editWidgets()} />
{#if canManageGuides}<GuidesDrawer bind:open={guidesOpen} {apps} />{/if}

<Dialog open={iconTarget !== null} title="Logo for {iconTarget?.name ?? ''}" description="Only you see this choice." maxWidth="620px" onclose={() => (iconTarget = null)}>
  {#if iconTarget}<BrandIconPicker bind:value={iconDraft} automatic={resolveBrandIcon(iconTarget)} label="Logo" />{/if}
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (iconTarget = null)}>Cancel</Button>
    <Button variant="primary" onclick={saveIcon}>Use this logo</Button>
  {/snippet}
</Dialog>

<style>
  .pg { --pg-gap: var(--space-4); display: flex; flex-direction: column; gap: calc(var(--space-5) * 2); max-width: 1144px; margin: 0 auto; padding: var(--space-4) var(--space-8) calc(var(--space-8) * 2); }
  .pg.is-wide { max-width: 1504px; }
  .pg.is-full { max-width: none; }
  .pg.is-dense { --pg-gap: var(--space-2); gap: var(--space-6); }

  h2 { margin: 0; font-size: 16px; line-height: 24px; font-weight: 600; }
  .pg-head { display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 var(--space-3); min-height: 24px; margin-bottom: var(--space-3); }
  .pg-head :global(.u-btn) { margin: -4px 0 -4px auto; align-self: center; }
  .pg-widgets h2 { margin-bottom: var(--space-3); }
  .pg-note { margin: 0; font-size: 14px; line-height: 20px; color: var(--ink-muted); }
  /* No gap for a board without widgets. */
  .pg-none { position: absolute; }
  /* Tools that run the homelab stand apart from what everyone uses. */
  .is-admin { padding-top: var(--space-8); border-top: 1px solid var(--line-strong); }

  .pg-grid { display: grid; gap: var(--pg-gap); }
  .pg-grid.is-cards { grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr)); }
  .pg-grid.is-compact { grid-template-columns: repeat(auto-fill, minmax(min(100%, 250px), 1fr)); }
  .pg-grid.is-tiles { grid-template-columns: repeat(auto-fill, minmax(min(calc(50% - 8px), 160px), 1fr)); }
  /* Kronos switches dragging links off; favorites need it. */
  .pg-grid :global(a[draggable='true']) { -webkit-user-drag: element; }
  .pg-grid :global(a[data-drop]) { outline: 2px solid var(--focus); outline-offset: 2px; }

  .pg-search { display: flex; align-items: center; gap: var(--space-3); height: 48px; padding: 0 var(--space-4); border-radius: var(--radius-lg); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink-muted); }
  .pg-search:focus-within { outline: 2px solid var(--focus); outline-offset: 0; }
  .pg-search input { flex: 1; min-width: 0; height: 100%; padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: 16px; }
  .pg-search input:focus { outline: none; }
  .pg-search input::placeholder { color: var(--ink-muted); opacity: 1; }
  .pg-search input::-webkit-search-cancel-button { display: none; }
  .pg-hint { font-size: 13px; white-space: nowrap; }

  .pg-tool { display: inline-flex; align-items: center; gap: var(--space-2); height: 32px; padding: 0 var(--space-3); border: 0; border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink); font: inherit; font-size: 13px; cursor: pointer; }
  .pg-tool:hover { background: var(--bg-200); }
  .pg-tool:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }

  @media (max-width: 760px) {
    .pg { gap: var(--space-8); padding: var(--space-3) var(--space-4) var(--space-12); }
  }
</style>
