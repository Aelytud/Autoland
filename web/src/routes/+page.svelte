<script lang="ts">
  import { aurora } from '$lib/constellation.js';
  import {
    Badge,
    BrandIconPicker,
    BrandMark,
    Button,
    Callout,
    ConfirmDialog,
    ContextMenu,
    Dialog,
    EmptyState,
    ErrorState,
    Icon,
    ListSkeleton,
    AsciiLayer,
    brandIcon,
    getKronosTheme,
    pushToast,
    registerHotkey,
    type BrandIcon,
    type MenuItem,
    Drawer,
    Input,
    Segmented,
    Select,
    Switch,
    TagInput,
    errorMessage
  } from '@aelytud/kronos-ui';
  import WallpaperArt from '$lib/components/WallpaperArt.svelte';
  import AppLogo, { logoCandidates } from '$lib/components/AppLogo.svelte';
  import { pictureToDataUrl, prefs, resetPrefs, savePrefs, type Wallpaper } from '$lib/prefs.svelte.js';
  import { portalApi } from '$lib/api/portal.js';
  import KetoWidget from '$lib/components/KetoWidget.svelte';
  import { redirectToLogin } from '$lib/api/client.js';
  import { iconUrlForTheme, resolveBrandIcon, resolveFallbackUiIcon } from '$lib/icons.js';
  import { session } from '$lib/state/session.svelte.js';
  import {
    bootstrapPortal,
    getPinnedIds,
    getPortalError,
    getPortalErrorCode,
    getPortalState,
    getRecentIds,
    getSettings,
    isPinned,
    isPortalLoading,
    isPortalRefreshing,
    loadPortal,
    recordLaunch,
    movePin,
    togglePin
  } from '$lib/state/portal.svelte.js';
  import type { GuideEntry, PortalApp } from '$lib/types/portal.js';
  import { KINDS, purposeOf, purposeScore, type Purpose } from '$lib/purposes.js';

  const settings = $derived(getSettings());
  const portal = $derived(getPortalState());
  const loading = $derived(isPortalLoading());
  const refreshing = $derived(isPortalRefreshing());
  const error = $derived(getPortalError());
  const errorCode = $derived(getPortalErrorCode());
  let dragged = $state<string | null>(null);
  let dropTarget = $state<string | null>(null);
  const pinnedIds = $derived(getPinnedIds());
  const recentIds = $derived(getRecentIds());
  const canRead = $derived(session.isAdmin || session.can('apps.read'));
  const canRefresh = $derived(session.isAdmin || session.can('apps.refresh'));
  const iconTheme = $derived<'light' | 'dark'>(getKronosTheme() === 'light' ? 'light' : 'dark');
  const isCompact = $derived(prefs.compact ?? (settings?.portal.defaultDensity === 'compact'));
  const greetingEnabled = $derived(settings?.widgets.greetingEnabled ?? true);
  const showStatusSummary = $derived(settings?.widgets.showStatsSummary ?? true);

  const apps = $derived((portal?.apps ?? []).slice().sort((a, b) => a.sortOrder - b.sortOrder));
  const health = $derived(portal?.health ?? {});
  const byId = $derived(new Map(apps.map((a) => [a.id, a])));
  const bySlug = $derived(new Map(apps.map((a) => [a.slug.toLowerCase(), a])));
  const pinned = $derived(pinnedIds.map((id) => byId.get(id)).filter((a): a is PortalApp => Boolean(a)));
  const recent = $derived(recentIds.map((id) => byId.get(id)).filter((a): a is PortalApp => Boolean(a) && !pinnedIds.includes(a!.id)).slice(0, 5));

  // --- Icons: the pack guesses from name and address; a choice made here wins -----------------
  const ICON_KEY = 'autoland:icons';
  let iconChoice = $state<Record<string, string | null>>(readIcons());
  function readIcons(): Record<string, string | null> {
    try {
      return JSON.parse(localStorage.getItem(ICON_KEY) ?? '{}') as Record<string, string | null>;
    } catch {
      return {};
    }
  }

  function autoIcon(a: PortalApp): BrandIcon | null {
    return resolveBrandIcon(a);
  }
  function iconFor(a: PortalApp): BrandIcon | null {
    if (a.id in iconChoice) return brandIcon(iconChoice[a.id]) ?? autoIcon(a);
    return autoIcon(a);
  }
  let iconTarget = $state<PortalApp | null>(null);
  let iconDraft = $state<string | null>(null);
  function openIconPicker(a: PortalApp): void {
    iconTarget = a;
    iconDraft = iconChoice[a.id] ?? null;
  }
  function saveIcon(): void {
    if (!iconTarget) return;
    const next = { ...iconChoice };
    if (iconDraft) next[iconTarget.id] = iconDraft;
    else delete next[iconTarget.id];
    iconChoice = next;
    localStorage.setItem(ICON_KEY, JSON.stringify(next));
    iconTarget = null;
  }

  // --- Purposes: what each app is for, in plain words -----------------------------------------
  /** Admins know their tools by name: those keep it as headline, everyday apps say what they are for. */
  function headline(a: PortalApp, p: Purpose): string {
    return p.kind === 'admin' ? a.name : p.title;
  }
  /** The small line under a card: the product's name when the headline is a purpose, and where it lives. */
  function via(a: PortalApp, title: string): string {
    let host = '';
    try {
      host = new URL(a.launchUrl, location.href).hostname;
    } catch {
      /* not a URL */
    }
    const parts = [title.toLowerCase() !== a.name.toLowerCase() ? a.name : null, a.publisher && a.publisher.toLowerCase() !== a.name.toLowerCase() ? a.publisher : null, host || null];
    return parts.filter(Boolean).join(' · ');
  }
  const items = $derived(apps.map((a) => ({ a, p: purposeOf(a, autoIcon(a)?.slug) })));
  const visible = $derived(items.filter((x) => !prefs.hidden.includes(x.a.id)));
  const everyday = $derived(visible.filter((x) => x.p.kind !== 'admin'));
  const adminItems = $derived(visible.filter((x) => x.p.kind === 'admin'));

  // --- Customize ------------------------------------------------------------------------------
  let customizing = $state(false);
  let pictureError = $state<string | null>(null);
  const WALLPAPERS: { value: Wallpaper; label: string }[] = [
    { value: 'meadow', label: 'Meadow' },
    { value: 'lake', label: 'Lake' },
    { value: 'forest', label: 'Forest' },
    { value: 'dusk', label: 'Dusk' },
    { value: 'ascii', label: 'ASCII' },
    { value: 'none', label: 'None' }
  ];
  async function pickPicture(e: Event): Promise<void> {
    const file = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    pictureError = null;
    try {
      savePrefs({ customImage: await pictureToDataUrl(file), wallpaper: 'custom' });
    } catch {
      pictureError = 'That file could not be read as a picture.';
    }
  }
  function toggleHidden(id: string, show: boolean): void {
    savePrefs({ hidden: show ? prefs.hidden.filter((h) => h !== id) : [...prefs.hidden, id] });
  }
  const hasBanner = $derived(prefs.wallpaper !== 'none' && (prefs.wallpaper !== 'custom' || Boolean(prefs.customImage)));
  const shelves = $derived(KINDS.map((k) => ({ ...k, items: everyday.filter((x) => x.p.kind === k.kind) })).filter((k) => k.items.length));
  const showAdminShelf = $derived(adminItems.length > 0 && (prefs.showAdmin || shelves.length === 0));
  const displayedItems = $derived(showAdminShelf ? [...everyday, ...adminItems] : everyday);
  const hasTogetherShelf = $derived(shelves.some((s) => s.kind === 'together'));
  const places = $derived(everyday.filter((x) => x.p.put));
  const customGuides = $derived(portal?.guides ?? []);
  const canManageGuides = $derived(session.isAdmin || session.canManageAccess);
  const groupTitles = $derived(new Map((portal?.groups ?? []).map((g) => [g.name, g.title])));

  // --- "Where does it go?" Admin Management ---------------------------------------------------
  let guidesOpen = $state(false);
  let guidesLoading = $state(false);
  let guidesSaving = $state(false);
  let guidesList = $state<GuideEntry[]>([]);
  let availableGroups = $state<string[]>([]);
  let deletingGuide = $state<GuideEntry | null>(null);
  let guideDeleting = $state(false);
  let editingGuideId = $state<string | null>(null);
  let guideTitle = $state('');
  let guideDesc = $state('');
  let guideBadge = $state('');
  let guideAppSlug = $state('');
  let guideDestName = $state('');
  let guideUrl = $state('');
  let guideGroups = $state<string[]>([]);
  let guideOrder = $state('0');

  function resetGuideForm(): void {
    editingGuideId = null;
    guideTitle = '';
    guideDesc = '';
    guideBadge = '';
    guideAppSlug = '';
    guideDestName = '';
    guideUrl = '';
    guideGroups = [];
    guideOrder = '0';
  }

  function startEditGuide(g: GuideEntry): void {
    editingGuideId = g.id;
    guideTitle = g.title;
    guideDesc = g.description ?? '';
    guideBadge = g.badge ?? '';
    guideAppSlug = g.appSlug ?? '';
    guideDestName = g.destinationName;
    guideUrl = g.url ?? '';
    guideGroups = [...g.groups];
    guideOrder = String(g.sortOrder);
  }

  async function openGuidesDrawer(): Promise<void> {
    guidesOpen = true;
    guidesLoading = true;
    try {
      const res = await portalApi.getGuides(true);
      guidesList = res.guides;
      availableGroups = res.availableGroups;
    } catch (err) {
      pushToast({ title: 'Could not load guides', description: errorMessage(err), tone: 'danger' });
    } finally {
      guidesLoading = false;
    }
  }

  function onPickGuideApp(slug: string): void {
    guideAppSlug = slug;
    if (slug) {
      const app = bySlug.get(slug.toLowerCase());
      if (app) {
        guideDestName = app.name;
        guideUrl = app.launchUrl;
      }
    }
  }

  async function saveGuide(): Promise<void> {
    const title = guideTitle.trim();
    const destinationName = guideDestName.trim();
    if (!title || !destinationName) {
      pushToast({ title: 'Enter what goes there and where it points', tone: 'warning' });
      return;
    }
    guidesSaving = true;
    try {
      const payload = {
        title,
        description: guideDesc.trim() || null,
        badge: guideBadge.trim() || null,
        appSlug: guideAppSlug.trim() || null,
        destinationName,
        url: guideUrl.trim() || null,
        groups: guideGroups,
        sortOrder: Number(guideOrder) || 0
      };
      if (editingGuideId) {
        await portalApi.updateGuide(editingGuideId, payload);
        pushToast({ title: 'Guide updated', tone: 'success' });
      } else {
        await portalApi.createGuide(payload);
        pushToast({ title: 'Guide added', tone: 'success' });
      }
      resetGuideForm();
      const [res] = await Promise.all([portalApi.getGuides(true), loadPortal(false)]);
      guidesList = res.guides;
      availableGroups = res.availableGroups;
    } catch (err) {
      pushToast({ title: 'Could not save guide', description: errorMessage(err), tone: 'danger' });
    } finally {
      guidesSaving = false;
    }
  }

  async function removeGuide(id: string): Promise<void> {
    try {
      await portalApi.deleteGuide(id);
      if (editingGuideId === id) resetGuideForm();
      const [res] = await Promise.all([portalApi.getGuides(true), loadPortal(false)]);
      guidesList = res.guides;
      availableGroups = res.availableGroups;
      pushToast({ title: 'Guide deleted', tone: 'info' });
    } catch (err) {
      pushToast({ title: 'Could not delete guide', description: errorMessage(err), tone: 'danger' });
    }
  }

  async function confirmRemoveGuide(): Promise<void> {
    if (!deletingGuide) return;
    guideDeleting = true;
    try {
      await removeGuide(deletingGuide.id);
      deletingGuide = null;
    } finally {
      guideDeleting = false;
    }
  }

  function resolveGuideApp(g: GuideEntry): PortalApp | undefined {
    return g.appSlug ? bySlug.get(g.appSlug.toLowerCase()) : undefined;
  }

  function resolveGuideHref(g: GuideEntry): string {
    return resolveGuideApp(g)?.launchUrl ?? g.url ?? '#';
  }

  // --- Search answers "what do you want to do?" -----------------------------------------------
  let query = $state('');
  let cursor = $state(0);
  let searchEl = $state<HTMLInputElement | null>(null);
  const guideResults = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return customGuides.filter((g) =>
      [g.title, g.description ?? '', g.destinationName, g.badge ?? ''].some((s) =>
        s.toLowerCase().includes(q)
      )
    );
  });

  const results = $derived.by(() => {
    const q = query.trim().toLowerCase();
    if (!q) return [];
    return items
      .map((x) => ({ ...x, s: purposeScore(x.a, x.p, q, groupTitles.get(x.a.group)) }))
      .filter((x) => x.s >= 0)
      .sort((x, y) => x.s - y.s || (x.p.kind === 'admin' ? 1 : 0) - (y.p.kind === 'admin' ? 1 : 0));
  });
  $effect(() => {
    void query;
    cursor = 0;
  });

  function onSearchKey(e: KeyboardEvent): void {
    const n = results.length;
    if (e.key === 'ArrowDown' && n) {
      e.preventDefault();
      cursor = (cursor + 1) % n;
    } else if (e.key === 'ArrowUp' && n) {
      e.preventDefault();
      cursor = (cursor - 1 + n) % n;
    } else if (e.key === 'Enter' && results[cursor]) {
      e.preventDefault();
      launch(results[cursor]!.a, e.ctrlKey || e.metaKey);
    } else if (e.key === 'Escape') {
      query = '';
    }
  }

  /** Apps open in a new tab unless this person chose "same tab" in Customize. */
  const newTab = $derived(prefs.openIn !== 'same');
  const linkTarget = $derived(newTab ? '_blank' : undefined);
  const linkRel = $derived(newTab ? 'noopener noreferrer' : undefined);

  function launch(a: PortalApp, forceNew = false, forceSame = false): void {
    recordLaunch(a.id);
    if (!forceSame && (forceNew || newTab)) window.open(a.launchUrl, '_blank', 'noopener,noreferrer');
    else window.location.href = a.launchUrl;
  }

  function star(a: PortalApp): void {
    const origin = document.activeElement;
    const was = isPinned(a.id);
    togglePin(a.id);
    // Reparenting a favorite can remove the focused star from the recent row.
    queueMicrotask(() => {
      if (origin?.isConnected || document.activeElement !== document.body) return;
      document.querySelector<HTMLElement>('[data-app="' + CSS.escape(a.id) + '"] a')?.focus();
    });
    pushToast({ title: was ? `${a.name} removed from favorites` : `${a.name} added to favorites`, tone: was ? 'info' : 'success' });
  }

  $effect(() => {
    const offs = [
      registerHotkey('/', () => searchEl?.focus(), { label: 'Search', group: 'Navigation' }),
      registerHotkey('r', () => void loadPortal(true), { label: 'Refresh the app list', group: 'Actions', when: () => canRefresh })
    ];
    return () => offs.forEach((off) => off());
  });

  // --- How things are, said once -----------------------------------------------------------------
  const broken = $derived(displayedItems.filter((x) => health[x.a.id]?.state === 'down'));
  const slow = $derived(displayedItems.filter((x) => health[x.a.id]?.state === 'degraded'));
  const statusLine = $derived.by(() => {
    const names = (xs: typeof displayedItems) => xs.map((x) => x.p.title).join(' and ');
    const issues = [];
    if (broken.length) issues.push(`${names(broken)} ${broken.length === 1 ? 'is' : 'are'} down.`);
    if (slow.length) issues.push(`${names(slow)} ${slow.length === 1 ? 'is' : 'are'} slow.`);
    if (issues.length) return { tone: broken.length ? 'danger' : 'warning', text: issues.join(' ') };
    const monitored = displayedItems.filter(({ a }) => !a.probeDisabled && health[a.id]?.state !== 'disabled');
    if (!monitored.length) return null;
    const pending = monitored.filter(({ a }) => health[a.id]?.state !== 'up').length;
    if (pending) return { tone: 'muted', text: `Waiting for ${pending} health ${pending === 1 ? 'check' : 'checks'}.` };
    return { tone: 'success', text: 'All monitored apps are working.' };
  });

  function host(url: string): string {
    try {
      return new URL(url).host;
    } catch {
      return url;
    }
  }

  function menuFor(target: HTMLElement): MenuItem[] {
    const a = byId.get(target.closest<HTMLElement>('[data-app]')?.dataset.app ?? '');
    if (!a) return [];
    return [
      { heading: a.name },
      newTab ? { label: 'Open in this tab', onSelect: () => launch(a, false, true) } : { label: 'Open in new tab', onSelect: () => launch(a, true) },
      { label: 'Copy link', hint: host(a.launchUrl), onSelect: () => void navigator.clipboard?.writeText(a.launchUrl).then(() => pushToast({ title: 'Link copied' })) },
      { separator: true },
      { label: isPinned(a.id) ? 'Remove from favorites' : 'Add to favorites', onSelect: () => star(a) },
      { label: 'Change icon…', onSelect: () => openIconPicker(a) }
    ];
  }

  let now = $state(new Date());
  $effect(() => {
    const timer = setInterval(() => {
      now = new Date();
    }, 30_000);
    return () => clearInterval(timer);
  });

  const greeting = $derived.by(() => {
    const h = now.getHours();
    const part = h < 5 ? 'Good night' : h < 12 ? 'Good morning' : h < 18 ? 'Good afternoon' : 'Good evening';
    const name = session.user?.displayName?.split(' ')[0] ?? session.user?.username;
    return name ? `${part}, ${name}` : part;
  });
  const dateTimeLine = $derived.by(() => {
    const day = new Intl.DateTimeFormat(undefined, { weekday: 'long', day: 'numeric', month: 'long' }).format(now);
    const time = new Intl.DateTimeFormat(undefined, {
      hour: '2-digit',
      minute: '2-digit',
      hour12: settings?.widgets.clockFormat === '12h'
    }).format(now);
    return `${day} · ${time}`;
  });
</script>

{#snippet logo(a: PortalApp, px: 30 | 32 | 44 | 60)}
  {@const customChoice = a.id in iconChoice && iconChoice[a.id] ? brandIcon(iconChoice[a.id]) : null}
  {@const icon = iconFor(a)}
  {@const uiIcon = resolveFallbackUiIcon(a)}
  <span class={`ln-icon is-${px}`}>
    {#if customChoice}
      <BrandMark icon={customChoice} size={Math.round(px * 0.5)} />
    {:else}
      <AppLogo sources={logoCandidates(a, icon?.slug, a.iconUrl ? iconUrlForTheme(a.iconUrl, iconTheme) : null)} size={Math.round(px * 0.62)} dark={iconTheme === 'dark'}>
        {#snippet fallback()}
          {#if icon}
            <BrandMark {icon} size={Math.round(px * 0.5)} />
          {:else if uiIcon}
            <Icon name={uiIcon} size={Math.round(px * 0.5)} />
          {:else}
            <span class="ln-letters">{a.name.slice(0, 2)}</span>
          {/if}
        {/snippet}
      </AppLogo>
    {/if}
  </span>
{/snippet}

{#snippet card(x: { a: PortalApp; p: Purpose }, active = false)}
  {@const st = health[x.a.id]?.state}
  {@const fav = isPinned(x.a.id)}
  <div class="ln-card-wrap" data-key-scope data-app={x.a.id}>
  <a class="ln-card" class:is-active={active} class:is-down={st === 'down'} href={x.a.launchUrl} target={linkTarget} rel={linkRel} onclick={() => recordLaunch(x.a.id)}>
    {@render logo(x.a, 44)}
    <span class="ln-card-body">
      <span class="ln-card-title">
        <strong>{headline(x.a, x.p)}</strong>
        {#if x.a.badge}<Badge tone="neutral">{x.a.badge}</Badge>{/if}
      </span>
      {#if x.p.what}<span class="ln-what">{x.p.what}</span>{/if}
      <span class="ln-via">
        {#if st === 'down'}<span class="ln-bad is-down">Not working right now</span> · {x.a.name}
        {:else if st === 'degraded'}<span class="ln-bad">Slow right now</span> · {x.a.name}
        {:else}{via(x.a, headline(x.a, x.p))}{/if}
      </span>
    </span>
  </a>
  <button type="button" class="ln-star" aria-keyshortcuts="F" class:is-on={fav} aria-pressed={fav} aria-label={fav ? `Remove ${x.a.name} from favorites` : `Add ${x.a.name} to favorites`} title={fav ? 'Remove from favorites' : 'Add to favorites'} onclick={() => star(x.a)}>
    <Icon name="star" size={16} />
  </button>
  </div>
{/snippet}

{#snippet chip(a: PortalApp, i: number)}
  <div class="ln-chip-wrap" data-key-scope style:--i={i} data-app={a.id}>
    <a class="ln-chip" class:drop-target={a.id === dropTarget}
      draggable={isPinned(a.id)}
      title={isPinned(a.id) ? a.name + ' · Drag or use Alt + Left/Right to reorder' : a.name}
      ondragstart={(e) => {
        if (!isPinned(a.id) || !e.dataTransfer) return;
        dragged = a.id;
        e.dataTransfer.effectAllowed = 'move';
        e.dataTransfer.setData('text/plain', a.id);
      }}
      ondragover={(e) => {
        if (!dragged || !isPinned(a.id)) return;
        e.preventDefault();
        dropTarget = a.id;
      }}
      ondragleave={() => dropTarget = null}
      ondragend={() => dragged = dropTarget = null}
      ondrop={(e) => {
        if (!dragged || !isPinned(a.id)) return;
        e.preventDefault();
        movePin(dragged, a.id);
        dragged = dropTarget = null;
      }}
      onkeydown={(e) => {
        if (!e.altKey || !isPinned(a.id) || !['ArrowLeft', 'ArrowRight'].includes(e.key)) return;
        e.preventDefault();
        e.stopPropagation();
        const neighbor = pinned[i + (e.key === 'ArrowLeft' ? -1 : 1)];
        if (neighbor) movePin(a.id, neighbor.id);
      }} href={a.launchUrl} target={linkTarget} rel={linkRel} onclick={() => recordLaunch(a.id)}>
      <span class="ln-chip-logo">{@render logo(a, isCompact ? 32 : 60)}</span>
      <span class="ln-chip-name">{a.name}</span>
    </a>
    <button type="button" class="ln-star is-chip" aria-keyshortcuts="F" class:is-on={isPinned(a.id)} aria-pressed={isPinned(a.id)} aria-label={isPinned(a.id) ? `Remove ${a.name} from favorites` : `Add ${a.name} to favorites`} title={isPinned(a.id) ? 'Remove from favorites' : 'Add to favorites'} onclick={() => star(a)}>
      <Icon name="star" size={13} />
    </button>
  </div>
{/snippet}

<ContextMenu itemsFor={menuFor}>
  <div class="ln" class:is-compact={isCompact}>
    <header class="ln-head" class:has-banner={hasBanner}>
      {#if hasBanner}<div class="ln-banner" class:aurora={prefs.wallpaper === 'ascii'} aria-hidden="true">{#if prefs.wallpaper === 'ascii'}<AsciiLayer variant={aurora} ink="rgb(153 246 228)" cell={11} strength={0.84} interactive />{:else}<WallpaperArt kind={prefs.wallpaper} image={prefs.customImage} />{/if}</div>
      {:else}<div class="ln-sand" aria-hidden="true"><AsciiLayer variant="sand" strength={0.14} interactive /></div>{/if}
      <button type="button" class="ln-custom" onclick={() => (customizing = true)}><Icon name="sliders" size={14} />Customize</button>
      {#if greetingEnabled}
        <p class="ln-date">{dateTimeLine}</p>
        <h1>{greeting}</h1>
      {:else}
        <h1>{settings?.portal.title || 'Autoland'}</h1>
        {#if settings?.portal.subtitle}<p class="ln-date">{settings.portal.subtitle}</p>{/if}
      {/if}
      <label class="ln-search">
        <Icon name="search" size={18} />
        <input bind:this={searchEl} bind:value={query} aria-keyshortcuts="C" type="search" placeholder="Search apps" aria-label="What do you want to do?" autocomplete="off" spellcheck="false" onkeydown={onSearchKey} />
        {#if query && results.length}<span class="ln-hint">↵ opens</span>{:else}<kbd class="u-kbd">/</kbd>{/if}
      </label>
      {#if portal && portal.healthEnabled && !query.trim() && prefs.showStatus && showStatusSummary && statusLine}
        <p class="ln-status is-{statusLine.tone}">{statusLine.text}</p>
      {/if}
    </header>

    {#if session.user && !canRead}
      <Callout tone="warning" word="Access">You are signed in but may not see any apps yet. Ask an admin to add you to an Autoland group.</Callout>
    {:else if error && !portal}
      {#if errorCode === 'authentik_credentials_required'}
        <ErrorState title="Sign in again to load your apps" description={error} retryLabel="Sign in" onretry={() => redirectToLogin()} />
      {:else}
        <ErrorState title="Could not load your apps" description={error} onretry={() => void bootstrapPortal()} />
      {/if}
    {:else if loading && !portal}
      <ListSkeleton rows={3} />
    {:else if query.trim()}
      {#if results.length || guideResults.length}
        {#if results.length}
          <div class="ln-cards" role="listbox" aria-label="Matches">
            {#each results as x, i (x.a.id)}{@render card(x, i === cursor)}{/each}
          </div>
        {/if}
        {#if guideResults.length}
          <section class="ln-where" aria-label="Matching guides">
            <h2>Where does it go?</h2>
            <ul>
              {#each guideResults as g (g.id)}
                {@const targetApp = resolveGuideApp(g)}
                <li>
                  <span class="ln-put-wrap">
                    <span class="ln-put">{g.title}</span>
                    {#if g.badge}<Badge tone="orange">{g.badge}</Badge>{/if}
                    {#if g.description}<span class="ln-where-desc">{g.description}</span>{/if}
                  </span>
                  <span class="ln-arrow" aria-hidden="true"><Icon name="arrow-right" size={14} /></span>
                  <a href={resolveGuideHref(g)} target={linkTarget} rel={linkRel} onclick={() => { if (targetApp) recordLaunch(targetApp.id); }}>
                    {#if targetApp}{@render logo(targetApp, 30)}{:else}<span class="ln-icon is-30"><Icon name="arrow-up-right" size={14} /></span>{/if}
                    <span>{g.destinationName}</span>
                    {#if targetApp && targetApp.name !== g.destinationName}<em>{targetApp.name}</em>{/if}
                  </a>
                </li>
              {/each}
            </ul>
          </section>
        {/if}
      {:else}
        <EmptyState title={`Nothing here for “${query.trim()}”`} description="Try a plain word like “films”, “scan” or “music”." />
      {/if}
    {:else if !apps.length}
      <EmptyState title="No apps yet" description="Apps you may open in Authentik show up here, and bookmarks your admin adds.">
        {#snippet action()}
          {#if canRefresh}<Button icon="refresh" loading={refreshing} onclick={() => void loadPortal(true)}>Check again</Button>{/if}
        {/snippet}
      </EmptyState>
      {#if settings?.widgets.keto.enabled}
        <div class="ln-keto"><KetoWidget meta={settings.widgets.keto} /></div>
      {/if}
    {:else}
      {#if prefs.showQuick}
        <section class="ln-quick" aria-label="Favorites and recently opened">
          {#if pinned.length}
            <div class="ln-row">
              <h2 class="ln-row-title"><Icon name="star" size={14} />Favorites</h2>
              <div class="ln-chips">
                {#each pinned as a, i (a.id)}{@render chip(a, i)}{/each}
              </div>
            </div>
          {:else}
            <p class="ln-fav-hint"><Icon name="star" size={14} />Tap the star on any app to keep it up here.</p>
          {/if}
          {#if recent.length}
            <div class="ln-row">
              <h2 class="ln-row-title"><Icon name="clock" size={14} />Recently opened</h2>
              <div class="ln-chips">
                {#each recent as a, i (a.id)}{@render chip(a, pinned.length + i)}{/each}
              </div>
            </div>
          {/if}
        </section>
      {/if}
      {#if prefs.showWhere && (customGuides.length > 0 || places.length > 1 || canManageGuides)}
        <section class="ln-where" aria-labelledby="ln-where">
          <div class="ln-where-head">
            <div>
              <h2 id="ln-where">Where does it go?</h2>
              <p class="ln-sub">Shared spots and where each kind of thing belongs for your groups.</p>
            </div>
            {#if canManageGuides}
              <Button size="sm" variant="ghost" icon="sliders" onclick={() => void openGuidesDrawer()}>Manage</Button>
            {/if}
          </div>
          {#if customGuides.length > 0 || places.length > 1}
            <ul>
              {#each customGuides as g (g.id)}
                {@const targetApp = resolveGuideApp(g)}
                <li>
                  <span class="ln-put-wrap">
                    <span class="ln-put">{g.title}</span>
                    {#if g.badge}<Badge tone="orange">{g.badge}</Badge>{/if}
                    {#if g.description}<span class="ln-where-desc">{g.description}</span>{/if}
                    {#if canManageGuides && g.groups.length > 0}
                      <span class="ln-where-groups">{g.groups.join(', ')}</span>
                    {/if}
                  </span>
                  <span class="ln-arrow" aria-hidden="true"><Icon name="arrow-right" size={14} /></span>
                  <a href={resolveGuideHref(g)} target={linkTarget} rel={linkRel} onclick={() => { if (targetApp) recordLaunch(targetApp.id); }}>
                    {#if targetApp}{@render logo(targetApp, 30)}{:else}<span class="ln-icon is-30"><Icon name="arrow-up-right" size={14} /></span>{/if}
                    <span>{g.destinationName}</span>
                    {#if targetApp && targetApp.name !== g.destinationName}<em>{targetApp.name}</em>{/if}
                  </a>
                </li>
              {/each}
              {#each places as x (x.a.id)}
                <li>
                  <span class="ln-put">{x.p.put}</span>
                  <span class="ln-arrow" aria-hidden="true"><Icon name="arrow-right" size={14} /></span>
                  <a data-app={x.a.id} href={x.a.launchUrl} target={linkTarget} rel={linkRel} onclick={() => recordLaunch(x.a.id)}>{@render logo(x.a, 30)}<span>{headline(x.a, x.p)}</span>{#if headline(x.a, x.p) !== x.a.name}<em>{x.a.name}</em>{/if}</a>
                </li>
              {/each}
            </ul>
          {:else if canManageGuides}
            <p class="ln-fav-hint">No custom group guides yet. Click <strong>Manage</strong> to add shared spots (e.g. group Immich albums, Halcyon servers, or Seafile storage) per Authentik group.</p>
          {/if}
        </section>
      {/if}

      {#each shelves as s (s.kind)}
        <section class="ln-shelf" aria-labelledby="ln-s-{s.kind}">
          <h2 id="ln-s-{s.kind}">{s.title}</h2>
          <div class="ln-cards">
            {#each s.items as x (x.a.id)}{@render card(x)}{/each}
          </div>
          {#if s.kind === 'together' && settings?.widgets.keto.enabled}<div class="ln-keto"><KetoWidget meta={settings.widgets.keto} /></div>{/if}
        </section>
      {/each}

      {#if showAdminShelf}
        <section class="ln-shelf" aria-labelledby="ln-s-admin">
          <h2 id="ln-s-admin">Infrastructure & admin</h2>
          <div class="ln-cards">
            {#each adminItems as x (x.a.id)}{@render card(x)}{/each}
          </div>
        </section>
      {/if}

      {#if !hasTogetherShelf && settings?.widgets.keto.enabled}
        <div class="ln-keto"><KetoWidget meta={settings.widgets.keto} /></div>
      {/if}

      {#if !shelves.length && !showAdminShelf}
        <EmptyState title="All apps are hidden" description="Turn apps back on in Customize, or search for any app above.">
          {#snippet action()}
            <Button icon="sliders" onclick={() => (customizing = true)}>Customize</Button>
          {/snippet}
        </EmptyState>
      {/if}


      <footer class="ln-foot">Star an app to keep it at the top. Right-click for more, like copying the link or changing the icon. <button type="button" onclick={() => (customizing = true)}>Customize this page</button></footer>
    {/if}
  </div>
</ContextMenu>

<Drawer title="Customize" description="Only you see these choices; they stay in this browser." open={customizing} size="sm" onclose={() => (customizing = false)}>
  <div class="cz">
    <section>
      <h3>Picture</h3>
      <div class="cz-walls">
        {#each WALLPAPERS as w (w.value)}
          <button type="button" class="cz-wall" class:is-on={prefs.wallpaper === w.value} aria-pressed={prefs.wallpaper === w.value} onclick={() => savePrefs({ wallpaper: w.value })}>
            <span class="cz-thumb">{#if w.value === 'ascii'}<span class="cz-ascii-prev">.:+=-:.</span>{:else if w.value !== 'none'}<WallpaperArt kind={w.value} thumb />{/if}</span>
            <span>{w.label}</span>
          </button>
        {/each}
        <label class="cz-wall" class:is-on={prefs.wallpaper === 'custom'}>
          <span class="cz-thumb">{#if prefs.customImage}<WallpaperArt kind="custom" image={prefs.customImage} />{:else}<Icon name="upload" size={18} />{/if}</span>
          <span>{prefs.customImage ? 'Your picture' : 'Upload…'}</span>
          <input type="file" accept="image/*" class="cz-file" onchange={(e) => void pickPicture(e)} />
        </label>
      </div>
      {#if prefs.customImage && prefs.wallpaper === 'custom'}<button type="button" class="cz-link" onclick={() => savePrefs({ customImage: null, wallpaper: 'meadow' })}>Remove your picture</button>{/if}
      {#if pictureError}<p class="cz-err">{pictureError}</p>{/if}
    </section>

    <section>
      <h3>Open apps</h3>
      <Segmented items={[{ value: 'new', label: 'In a new tab' }, { value: 'same', label: 'In this tab' }]} value={prefs.openIn} onchange={(v) => savePrefs({ openIn: v === 'same' ? 'same' : 'new' })} />
    </section>

    <section>
      <h3>Cards</h3>
      <Segmented items={[{ value: 'comfortable', label: 'With descriptions' }, { value: 'compact', label: 'Compact' }]} value={isCompact ? 'compact' : 'comfortable'} onchange={(v) => savePrefs({ compact: v === 'compact' })} />
    </section>

    <section class="cz-switches">
      <h3>Show</h3>
      <Switch label="How everything is doing" checked={prefs.showStatus} onchange={(v) => savePrefs({ showStatus: v })} />
      <Switch label="Favorites and recently opened" checked={prefs.showQuick} onchange={(v) => savePrefs({ showQuick: v })} />
      <Switch label="“Where does it go?”" checked={prefs.showWhere} onchange={(v) => savePrefs({ showWhere: v })} />
      <Switch label="Infrastructure and admin tools" checked={prefs.showAdmin} onchange={(v) => savePrefs({ showAdmin: v })} />
    </section>

    <section class="cz-switches">
      <h3>Apps</h3>
      <p class="cz-note">Hide what you never use. It stays reachable through the search.</p>
      {#each items as x (x.a.id)}
        <div class="cz-app">
          {@render logo(x.a, 30)}
          <span><strong>{x.a.name}</strong>{#if x.p.title !== x.a.name}<em>{x.p.title}</em>{/if}</span>
          <Switch label={`Show ${x.a.name}`} hideLabel checked={!prefs.hidden.includes(x.a.id)} onchange={(v) => toggleHidden(x.a.id, v)} />
        </div>
      {/each}
    </section>
  </div>
  {#snippet footer()}
    <Button variant="ghost" onclick={resetPrefs}>Reset</Button>
    <Button variant="primary" onclick={() => (customizing = false)}>Done</Button>
  {/snippet}
</Drawer>

<Dialog open={Boolean(iconTarget)} title={`Icon for ${iconTarget?.name ?? ''}`} description="Only you see this choice." maxWidth="620px" onclose={() => (iconTarget = null)}>
  {#if iconTarget}
    <BrandIconPicker bind:value={iconDraft} automatic={autoIcon(iconTarget)} label="Logo" />
  {/if}
  {#snippet footer()}
    <Button variant="ghost" onclick={() => (iconTarget = null)}>Cancel</Button>
    <Button variant="primary" onclick={saveIcon}>Use this icon</Button>
  {/snippet}
</Dialog>

<Drawer title="Manage “Where does it go?”" description="Create group-specific pointers so colleagues see shared Immich albums, Halcyon allocations, or Seafile shares right on their start page." open={guidesOpen} size="md" onclose={() => { guidesOpen = false; resetGuideForm(); }}>
  <div class="cz-guides">
    <div class="cz-guide-form">
      <Input bind:value={guideTitle} label="What is it for?" placeholder="e.g. Shared group photos, Team storage, Event server" />
      <Input bind:value={guideDesc} label="Short hint (optional)" placeholder="e.g. Upload & view photos in our shared group album" />
      <div class="cz-guide-row">
        <Input bind:value={guideBadge} label="Badge (optional)" placeholder="e.g. 25 GB free · Group album" />
        <Input bind:value={guideOrder} type="number" label="Sort order" />
      </div>
      <Select
        value={guideAppSlug}
        label="Target app"
        options={[
          { value: '', label: 'Custom destination URL' },
          ...apps.map((a) => ({ value: a.slug, label: `${a.name} (${a.slug})` }))
        ]}
        onchange={onPickGuideApp}
      />
      <Input bind:value={guideDestName} label="Destination label" placeholder="e.g. Immich, Halcyon, Seafile" />
      {#if !guideAppSlug}
        <Input bind:value={guideUrl} label="Destination URL" placeholder="https://..." />
      {/if}
      <TagInput bind:value={guideGroups} suggestions={availableGroups} label="Visible to groups (empty = everyone)" placeholder="Add group name..." />
      <div class="cz-guide-actions">
        {#if editingGuideId}
          <Button size="sm" variant="ghost" onclick={resetGuideForm}>Cancel edit</Button>
        {/if}
        <Button size="sm" variant="primary" loading={guidesSaving} onclick={() => void saveGuide()}>
          {editingGuideId ? 'Update guide' : 'Add guide'}
        </Button>
      </div>
    </div>

    {#if guidesLoading}
      <p class="cz-note">Loading guides…</p>
    {:else if guidesList.length === 0}
      <p class="cz-note">No custom group guides created yet.</p>
    {:else}
      <ul class="cz-guide-list">
        {#each guidesList as g (g.id)}
          <li>
            <div class="cz-guide-item">
              <div class="cz-guide-title">
                <strong>{g.title}</strong>
                {#if g.badge}<Badge tone="orange">{g.badge}</Badge>{/if}
              </div>
              <span>{g.destinationName} · {g.groups.length ? g.groups.join(', ') : 'Everyone'}</span>
            </div>
            <div class="cz-guide-btns">
              <Button size="sm" variant="ghost" onclick={() => startEditGuide(g)}>Edit</Button>
              <Button size="sm" variant="ghost" onclick={() => (deletingGuide = g)}>Delete</Button>
            </div>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
</Drawer>

<ConfirmDialog
  open={Boolean(deletingGuide)}
  title={deletingGuide ? `Delete “${deletingGuide.title}”?` : 'Delete guide?'}
  description="This removes the guide from everyone's start page immediately."
  confirmLabel="Delete guide"
  tone="danger"
  loading={guideDeleting}
  onclose={() => {
    if (!guideDeleting) deletingGuide = null;
  }}
  onconfirm={() => void confirmRemoveGuide()}
/>

<style>
  .ln { display: flex; flex-direction: column; gap: var(--space-12); max-width: 1080px; margin: 0 auto; padding: var(--space-6) var(--space-8) var(--space-12); }
  .ln-head { position: relative; display: flex; flex-direction: column; align-items: center; padding: var(--space-12) var(--space-6) var(--space-8); border-radius: var(--radius-lg); text-align: center; isolation: isolate; }
  .ln-head.has-banner { padding: calc(var(--space-12) + var(--space-4)) var(--space-6) calc(var(--space-8) + var(--space-2)); overflow: hidden; box-shadow: 0 0 0 1px var(--line-strong); }
  .ln-banner.aurora, .cz-ascii-prev { background: linear-gradient(125deg, rgb(18 60 70), rgb(17 24 46) 52%, rgb(65 49 106)); color: rgb(153 246 228); }
  .ln-banner { position: absolute; inset: 0; z-index: -2; }
  /* Without a banner: a still grain at the edges of the header that the pointer stirs up. */
  .ln-sand { position: absolute; inset: 0; z-index: -2; border-radius: inherit; overflow: hidden; mask-image: radial-gradient(ellipse 70% 90% at 50% 50%, transparent 35%, black 95%); }
  .ln-head.has-banner::before { content: ''; position: absolute; inset: 0; z-index: -1; background: linear-gradient(180deg, rgb(0 0 0 / 0.12), rgb(0 0 0 / 0.38)); }
  .ln-head.has-banner .ln-date, .ln-head.has-banner h1, .ln-head.has-banner .ln-status { color: white; text-shadow: 0 1px 12px rgb(0 0 0 / 0.35); }
  .ln-head.has-banner .ln-search { background: color-mix(in srgb, var(--bg-000) 92%, transparent); backdrop-filter: blur(12px); box-shadow: 0 10px 30px -12px rgb(0 0 0 / 0.45); }
  .ln-custom { position: absolute; top: var(--space-3); right: var(--space-3); display: inline-flex; align-items: center; gap: var(--space-2); height: 34px; padding: 0 var(--space-3); border: 0; border-radius: var(--radius-lg); background: var(--bg-100); color: var(--ink-muted); font: inherit; font-size: 12px; cursor: pointer; }
  .ln-head.has-banner .ln-custom { background: rgb(0 0 0 / 0.3); color: white; backdrop-filter: blur(8px); }
  .ln-custom:hover { color: var(--ink); }
  .ln-head.has-banner .ln-custom:hover { background: rgb(0 0 0 / 0.45); color: white; }
  .ln-custom:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .ln-date { margin: 0; color: var(--ink-muted); font-size: 14px; }
  .ln-head h1 { margin: var(--space-1) 0 var(--space-6); font-size: 32px; font-weight: 600; letter-spacing: -0.02em; line-height: 1.15; }
  .ln-search { display: flex; align-items: center; gap: var(--space-3); width: min(620px, 100%); height: 52px; padding: 0 var(--space-4) 0 var(--space-5); border-radius: calc(var(--radius-lg) * 2); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink-muted); transition: box-shadow 120ms ease; }
  .ln-search:focus-within { background: var(--bg-000); box-shadow: inset 0 0 0 1px var(--control-border-active), 0 0 0 3px color-mix(in srgb, var(--focus) 25%, transparent); }
  .ln-search input { flex: 1; min-width: 0; height: 100%; border: 0; background: none; color: var(--ink); font: inherit; font-size: 16px; }
  .ln-search input:focus { outline: none; }
  .ln-search input::-webkit-search-cancel-button { display: none; }
  .ln-hint { font-size: 13px; white-space: nowrap; }
  .ln-status { display: inline-flex; align-items: center; gap: var(--space-2); margin: var(--space-3) 0 0; font-size: 14px; color: var(--ink-muted); }
  .ln-status.is-danger { color: var(--ink); }

  .ln-bad { color: var(--warning); }
  .ln-bad.is-down { color: var(--danger); }

  .ln-quick { display: flex; flex-direction: column; gap: var(--space-6); width: min(100%, 928px); margin: 0 auto; }
  .ln-row { display: flex; align-items: center; flex-direction: column; gap: var(--space-3); }
  .ln-row-title { display: inline-flex; align-items: center; gap: var(--space-2); margin: 0; font-size: 13px; font-weight: 600; color: var(--ink-muted); }
  .ln-chips { display: flex; width: 100%; justify-content: center; flex-wrap: wrap; gap: var(--space-3); }
  .ln-fav-hint { display: inline-flex; align-items: center; gap: var(--space-2); margin: 0; padding: var(--space-2) var(--space-4); border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line); font-size: 14px; color: var(--ink-muted); align-self: center; }
  /* Kronos disables native link dragging globally. Only favorites opt in. */
  .ln-chip[draggable="true"] { -webkit-user-drag: element; user-select: none; }
  .ln-chip.drop-target { outline: 2px solid var(--focus); }
  .ln-chip-wrap { width: min(176px, calc(50% - 6px)); min-width: 0; position: relative; animation: ln-rise 240ms cubic-bezier(0.2, 0.8, 0.2, 1) both; animation-delay: calc(var(--i) * 30ms); }
  .ln-card-wrap { position: relative; display: flex; min-width: 0; }
  .ln-card-wrap > .ln-card { flex: 1; min-width: 0; padding-right: var(--space-12); }
  .ln-star { position: absolute; top: var(--space-2); right: var(--space-2); display: grid; place-items: center; width: 30px; height: 30px; padding: 0; border: 0; border-radius: var(--radius-md); background: transparent; color: var(--ink-subtle); cursor: pointer; opacity: 0; transition: opacity 120ms ease, color 120ms ease, background-color 120ms ease, scale 160ms cubic-bezier(0.34, 1.5, 0.64, 1); }
  .ln-star.is-chip { top: 4px; right: 4px; width: 26px; height: 26px; }
  .ln-card-wrap:hover .ln-star, .ln-chip-wrap:hover .ln-star, .ln-star:focus-visible, .ln-star.is-on { opacity: 1; }
  .ln-star:hover { background: var(--hover); color: var(--ink); }
  .ln-star.is-on { color: var(--warning); }
  .ln-star.is-on :global(svg) { fill: currentColor; }
  .ln-star:active { scale: 0.86; }
  .ln-star:focus-visible { outline: 2px solid var(--focus); outline-offset: 1px; }
  @media (hover: none) { .ln-star { opacity: 1; } }
  .ln-chip { position: relative; display: flex; flex-direction: column; align-items: center; gap: var(--space-3); width: 100%; padding: var(--space-6) var(--space-3) var(--space-5); border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line); color: var(--ink); text-decoration: none; transition: background-color 140ms ease, box-shadow 140ms ease, translate 180ms cubic-bezier(0.2, 0.8, 0.2, 1); }
  .ln-chip-logo { display: grid; place-items: center; transition: scale 200ms cubic-bezier(0.34, 1.5, 0.64, 1); }
  .ln-chip:hover .ln-chip-logo { scale: 1.06; }
  .ln-chip:active { scale: 0.97; }
  .ln-chip-name { max-width: 100%; font-size: 15px; line-height: 18px; font-weight: 500; text-align: center; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  @keyframes ln-rise { from { opacity: 0; translate: 0 6px; } to { opacity: 1; translate: none; } }
  .ln-chip:hover { background: var(--bg-200); box-shadow: inset 0 0 0 1px var(--line-strong); }

  h2 { margin: 0; font-size: 17px; font-weight: 600; }
  .ln-sub { margin: var(--space-1) 0 var(--space-3); font-size: 14px; color: var(--ink-muted); }
  .ln-shelf h2 { margin-bottom: var(--space-3); }

  .ln-where-head { display: flex; align-items: flex-start; justify-content: space-between; gap: var(--space-3); }
  .ln-where ul { list-style: none; margin: 0; padding: var(--space-1) 0; border-radius: var(--radius-lg); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); }
  .ln-where li { display: grid; grid-template-columns: minmax(0, 1fr) 24px minmax(0, 1fr); align-items: center; gap: var(--space-3); padding: var(--space-2) var(--space-4); }
  .ln-where li + li { border-top: 1px solid var(--line); }
  .ln-put-wrap { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1) var(--space-2); min-width: 0; }
  .ln-where-desc { flex-basis: 100%; font-size: 13px; color: var(--ink-muted); }
  .ln-where-groups { font-size: 11px; color: var(--ink-subtle); font-family: var(--font-mono); }
  .ln-put { font-size: 15px; }
  .ln-arrow { color: var(--ink-subtle); display: grid; place-items: center; }
  .ln-where a { display: inline-flex; align-items: center; gap: var(--space-3); justify-self: start; padding: var(--space-1) var(--space-3) var(--space-1) var(--space-1); border-radius: var(--radius-md); color: var(--ink); text-decoration: none; font-size: 15px; font-weight: 500; }
  .ln-where a:hover { background: var(--bg-000); }
  .ln-where a em { font-style: normal; font-weight: 400; font-size: 14px; color: var(--ink-subtle); }

  .ln-cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 300px), 1fr)); gap: var(--space-3); }
  .ln-card { display: flex; align-items: flex-start; gap: var(--space-3); padding: var(--space-4) var(--space-12) var(--space-4) var(--space-4); border-radius: var(--radius-lg); background: var(--bg-000); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink); text-decoration: none; transition: box-shadow 120ms ease, background-color 120ms ease; }
  .ln-card:hover, .ln-card.is-active { background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--ink-subtle); }
  .ln-card:focus-visible, .ln-chip:focus-visible, .ln-where a:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .ln-card.is-down { opacity: 0.75; }
  .ln-card-body { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; flex: 1; }
  .ln-card-title { display: flex; align-items: center; gap: var(--space-2); flex-wrap: nowrap; min-width: 0; }
  .ln-card-body strong { font-size: 16px; font-weight: 600; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ln-what { font-size: 14px; color: var(--ink-muted); line-height: 1.4; }
  .ln-via { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; margin-top: var(--space-2); font-size: 13px; color: var(--ink-subtle); }
  .ln-keto { margin-top: var(--space-6); }

  .ln-icon { display: grid; place-items: center; flex: none; background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink); overflow: hidden; }
  .ln-icon.is-30 { width: 30px; height: 30px; border-radius: var(--radius-md); }
  .ln-icon.is-32 { width: 32px; height: 32px; border-radius: var(--radius-md); }
  .ln-icon.is-44 { width: 44px; height: 44px; border-radius: var(--radius-lg); }
  .ln-icon.is-60 { width: 60px; height: 60px; border-radius: var(--radius-lg); }
  .ln-letters { font-weight: 600; color: var(--ink-muted); }
  .ln-icon.is-30 .ln-letters { font-size: 10px; }
  .ln-icon.is-32 .ln-letters { font-size: 11px; }
  .ln-icon.is-44 .ln-letters { font-size: 15px; }
  .ln-icon.is-60 .ln-letters { font-size: 20px; }

  .ln-foot { padding-top: var(--space-4); font-size: 13px; color: var(--ink-subtle); text-align: center; }
  .ln-foot button, .cz-link { padding: 0; border: 0; background: none; color: var(--ink-muted); font: inherit; font-size: 12px; text-decoration: underline; cursor: pointer; }

  .ln.is-compact .ln-cards { grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: var(--space-2); }
  .ln.is-compact .ln-card { align-items: center; padding: var(--space-3) var(--space-12) var(--space-3) var(--space-3); }
  .ln.is-compact .ln-chips { gap: var(--space-2); }
  .ln.is-compact .ln-chip-wrap { width: min(220px, calc(50% - 4px)); }
  .ln.is-compact .ln-chip { flex-direction: row; min-height: 54px; padding: var(--space-3) var(--space-12) var(--space-3) var(--space-3); gap: var(--space-2); }
  .ln.is-compact .ln-chip-logo { flex: none; }
  .ln.is-compact .ln-chip-name { font-size: 14px; text-align: left; }
  @media (max-width: 480px) { .ln.is-compact .ln-chip-wrap { width: 100%; } }
  .ln.is-compact .ln-star { top: 50%; right: 8px; transform: translateY(-50%); }
  .ln.is-compact .ln-what { display: none; }
  .ln.is-compact .ln-via { margin-top: 0; }

  .cz-ascii-prev { font-family: var(--font-mono); font-size: 11px; letter-spacing: 2px; color: var(--ink-subtle); }
  .cz-guides { display: flex; flex-direction: column; gap: var(--space-5); }
  .cz-guide-form { display: flex; flex-direction: column; gap: var(--space-3); }
  .cz-guide-row { display: grid; grid-template-columns: 1fr 110px; gap: var(--space-3); }
  .cz-guide-actions { display: flex; justify-content: flex-end; gap: var(--space-2); }
  .cz-guide-list { list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; border-top: 1px solid var(--line); }
  .cz-guide-list li { display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); padding: var(--space-3) 0; border-bottom: 1px solid var(--line); }
  .cz-guide-item { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .cz-guide-title { display: flex; align-items: center; gap: var(--space-2); font-size: 13px; }
  .cz-guide-item > span { font-size: 12px; color: var(--ink-muted); }
  .cz-guide-btns { display: flex; gap: var(--space-1); flex: none; }

  .cz { display: flex; flex-direction: column; gap: var(--space-6); }
  .cz h3 { margin: 0 0 var(--space-3); font-size: 13px; font-weight: 600; }
  .cz-walls { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--space-3); }
  .cz-wall { position: relative; display: flex; flex-direction: column; gap: var(--space-2); padding: 0; border: 0; background: none; color: var(--ink); font: inherit; font-size: 12px; text-align: left; cursor: pointer; }
  .cz-thumb { display: grid; place-items: center; height: 64px; border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink-muted); overflow: hidden; }
  .cz-wall.is-on .cz-thumb { box-shadow: 0 0 0 2px var(--ink); }
  .cz-wall:focus-visible .cz-thumb, .cz-wall:focus-within .cz-thumb { outline: 2px solid var(--focus); outline-offset: 2px; }
  .cz-file { position: absolute; inset: 0; opacity: 0; cursor: pointer; }
  .cz-link { margin-top: var(--space-3); }
  .cz-err { margin: var(--space-2) 0 0; font-size: 12px; color: var(--danger); }
  .cz-switches { display: flex; flex-direction: column; gap: var(--space-3); }
  .cz-note { margin: calc(var(--space-2) * -1) 0 var(--space-1); font-size: 12px; color: var(--ink-muted); }
  .cz-app { display: flex; align-items: center; gap: var(--space-3); }
  .cz-app > span:nth-child(2) { display: flex; flex-direction: column; flex: 1; min-width: 0; }
  .cz-app strong { font-size: 13px; font-weight: 500; }
  .cz-app em { font-style: normal; font-size: 12px; color: var(--ink-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

  @media (max-width: 760px) {
    .ln { padding: var(--space-6) var(--space-4) var(--space-8); gap: var(--space-8); }
    .ln-where li { grid-template-columns: 1fr; gap: var(--space-1); }
    .ln-arrow { display: none; }
  }
</style>
