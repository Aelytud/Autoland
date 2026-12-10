<script lang="ts">
  import '../app.css';
  import type { Snippet } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import {
    KronosShell,
    getKronosTheme,
    type CommandGroup,
    type NavGroupDef,
    type StatusLineSegment
  } from '@aelytud/kronos-ui';
  import { session } from '$lib/state/session.svelte.js';
  import {
    closeSse,
    getDensity,
    getSettings,
    getPinnedIds,
    getPortalState,
    getSelectedGroup,
    isPortalRefreshing,
    loadPortal,
    setSelectedGroup,
    toggleDensity
  } from '$lib/state/portal.svelte.js';

  interface Props {
    children: Snippet;
  }

  let { children }: Props = $props();

  let nowClock = $state('');

  function updateClock(): void {
    const use12h = getSettings()?.widgets.clockFormat === '12h';
    nowClock = new Intl.DateTimeFormat(undefined, {
      hour: '2-digit',
      minute: '2-digit',
      hour12: use12h
    }).format(new Date());
  }

  const onLogin = $derived(page.url.pathname.startsWith('/login'));

  // Anonymous users are redirected to /login by the API client (401 handler).
  $effect(() => {
    if (onLogin) return;
    void session.load().then((user) => {
      if (user) {
        if (session.isAdmin || session.can('apps.read')) {
          void loadPortal(false);
        }
      }
    });
    return () => {
      closeSse();
    };
  });

  $effect(() => {
    updateClock();
    const timer = setInterval(updateClock, 15000);
    return () => clearInterval(timer);
  });

  const settings = $derived(getSettings());
  const portal = $derived(getPortalState());
  const selectedGroup = $derived(getSelectedGroup());
  const pinnedIds = $derived(getPinnedIds());
  const density = $derived(getDensity());
  const refreshing = $derived(isPortalRefreshing());
  const currentPath = $derived(page.url.pathname);
  const activeTheme = $derived(getKronosTheme());
  const canRefresh = $derived(session.isAdmin || session.can('apps.refresh'));

  const healthSummary = $derived.by(() => {
    const list = portal?.apps ?? [];
    const healthMap = portal?.health ?? {};
    if (!portal?.healthEnabled || list.length === 0) return null;
    let up = 0;
    let down = 0;
    let total = 0;
    for (const app of list) {
      if (app.probeDisabled) continue;
      total += 1;
      const st = healthMap[app.id]?.state;
      if (st === 'up' || st === 'degraded') up += 1;
      else if (st === 'down') down += 1;
    }
    return { up, down, total };
  });

  function selectView(group: string): void {
    setSelectedGroup(group);
    if (currentPath !== '/') {
      void goto('/');
    }
  }

  const navGroups = $derived.by<NavGroupDef[]>(() => {
    const viewItems = [
      {
        label: 'All applications',
        active: currentPath === '/' && selectedGroup === 'All',
        count: portal?.apps.length ?? 0,
        shortcut: 'g a',
        onClick: () => selectView('All')
      }
    ];

    if (pinnedIds.length > 0) {
      viewItems.push({
        label: 'Pinned',
        active: currentPath === '/' && selectedGroup === 'Pinned',
        count: pinnedIds.length,
        shortcut: 'g p',
        onClick: () => selectView('Pinned')
      });
    }

    const groups: NavGroupDef[] = [
      {
        items: [
          {
            label: 'Search',
            shortcut: 'mod+k',
            onClick: () => window.dispatchEvent(new Event('kronos:command'))
          }
        ]
      },
      {
        title: 'Views',
        items: viewItems
      }
    ];

    if ((portal?.groups.length ?? 0) > 0) {
      groups.push({
        title: 'Groups',
        items: (portal?.groups ?? []).map((grp) => ({
          label: grp.title,
          active: currentPath === '/' && selectedGroup === grp.name,
          onClick: () => selectView(grp.name)
        }))
      });
    }

    if (session.user) {
      const layoutItems: NavGroupDef['items'] = [
        {
          label: density === 'compact' ? 'Table view' : 'Grid view',
          shortcut: 'v',
          onClick: () => toggleDensity()
        }
      ];
      if (canRefresh) {
        layoutItems.push({
          label: refreshing ? 'Refreshing…' : 'Refresh catalog',
          shortcut: 'r',
          onClick: () => void loadPortal(true)
        });
      }
      if (session.canViewAccess) {
        layoutItems.push({
          label: 'Access & permissions',
          href: '/access',
          active: currentPath === '/access',
          shortcut: 'g x'
        });
      }
      groups.push({
        title: 'Portal',
        items: layoutItems
      });
    }

    return groups;
  });

  const commandGroups = $derived.by<CommandGroup[]>(() => {
    const appItems = (portal?.apps ?? []).map((app) => ({
      label: app.name,
      hint: app.group,
      onRun: () => {
        if (app.openInNewTab) {
          window.open(app.launchUrl, '_blank', 'noopener,noreferrer');
        } else {
          window.location.href = app.launchUrl;
        }
      }
    }));

    const actions: CommandGroup['items'] = [
      {
        label: density === 'compact' ? 'Switch to Grid view' : 'Switch to Table view',
        shortcut: 'v',
        onRun: () => toggleDensity()
      }
    ];

    if (canRefresh) {
      actions.unshift({
        label: 'Refresh catalog',
        hint: 'Authentik sync',
        shortcut: 'r',
        onRun: () => void loadPortal(true)
      });
    }

    if (session.canViewAccess) {
      actions.push({
        label: 'Access & permissions',
        shortcut: 'g x',
        onRun: () => void goto('/access')
      });
    }

    if (settings?.widgets.keto.enabled && settings.widgets.keto.publicUrl) {
      const ketoUrl = settings.widgets.keto.publicUrl;
      actions.push({
        label: 'Open Keto Workspaces',
        hint: ketoUrl,
        onRun: () => {
          window.open(ketoUrl, '_blank', 'noopener,noreferrer');
        }
      });
    }

    if (session.user && session.user.method !== 'dev') {
      actions.push({
        label: 'Sign out',
        onRun: () => void session.logout()
      });
    }

    return [
      { title: 'Applications', items: appItems },
      { title: 'Actions', items: actions }
    ];
  });

  const statusLeft = $derived.by<StatusLineSegment[]>(() => {
    const segs: StatusLineSegment[] = [
      { text: '1:portal', active: currentPath === '/', href: '/' }
    ];
    if (session.canViewAccess) {
      segs.push({ text: '2:access', active: currentPath === '/access', href: '/access' });
    }
    if (settings?.widgets.keto.enabled) {
      segs.push({ text: '3:keto', href: settings.widgets.keto.publicUrl || undefined });
    }
    return segs;
  });

  const statusRight = $derived.by<StatusLineSegment[]>(() => {
    const segs: StatusLineSegment[] = [];
    if (healthSummary && healthSummary.total > 0) {
      segs.push({
        text: `${healthSummary.up}/${healthSummary.total} up`,
        tone: healthSummary.down > 0 ? 'danger' : 'success'
      });
    }
    segs.push({ text: activeTheme });
    if (nowClock) {
      segs.push({ text: nowClock });
    }
    return segs;
  });
</script>

{#if onLogin}
  {@render children()}
{:else}
<KronosShell
  appId="autoland"
  appName={settings?.portal.title || 'autoland'}
  appSub={settings?.portal.subtitle || 'portal'}
  showRail={false}
  {navGroups}
  {commandGroups}
  principal={session.shellPrincipal}
  accessHref={session.canViewAccess ? '/access' : undefined}
  onSignOut={() => void session.logout()}
  {statusLeft}
  {statusRight}
>
  {@render children()}
</KronosShell>
{/if}
