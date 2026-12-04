<script lang="ts">
  import '../app.css';
  import type { Snippet } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import {
    Button,
    KronosShell,
    Status,
    UserRow,
    getKronosTheme,
    type AelytudAppEntry,
    type AelytudPrincipal,
    type CommandGroup,
    type NavGroupDef,
    type StatusLineSegment
  } from '@aelytud/kronos-ui';
  import { autolandApi } from '$lib/api/autoland.js';
  import {
    closeSse,
    getDensity,
    getMeState,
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
    const use12h = getMeState()?.widgets.clockFormat === '12h';
    nowClock = new Intl.DateTimeFormat(undefined, {
      hour: '2-digit',
      minute: '2-digit',
      hour12: use12h
    }).format(new Date());
  }

  $effect(() => {
    void loadPortal(false);
    return () => {
      closeSse();
    };
  });

  $effect(() => {
    updateClock();
    const timer = setInterval(updateClock, 15000);
    return () => clearInterval(timer);
  });

  const me = $derived(getMeState());
  const portal = $derived(getPortalState());
  const selectedGroup = $derived(getSelectedGroup());
  const pinnedIds = $derived(getPinnedIds());
  const density = $derived(getDensity());
  const refreshing = $derived(isPortalRefreshing());
  const currentPath = $derived(page.url.pathname);
  const activeTheme = $derived(getKronosTheme());

  const apps: AelytudAppEntry[] = [
    { id: 'autoland', name: 'Autoland', href: '/', icon: 'home', description: 'Portal' },
    { id: 'keto', name: 'Keto', href: '#keto', icon: 'terminal', description: 'Workspaces' },
    { id: 'halcyon', name: 'Halcyon', href: '#halcyon', icon: 'server', description: 'Game panel' },
    { id: 'homemanager', name: 'Homemanager', href: '#homemanager', icon: 'activity', description: 'Smart home' }
  ];

  const shellPrincipal = $derived<AelytudPrincipal | null>(
    me
      ? {
          uid: me.principal.uid,
          username: me.principal.username,
          email: me.principal.email ?? undefined,
          groups: me.principal.groups,
          isAdmin: me.principal.isAdmin
        }
      : null
  );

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

    if (me) {
      groups.push({
        title: 'Layout',
        items: [
          {
            label: density === 'compact' ? 'Table view' : 'Grid view',
            shortcut: 'v',
            onClick: () => toggleDensity()
          },
          {
            label: refreshing ? 'Refreshing…' : 'Refresh catalog',
            shortcut: 'r',
            onClick: () => void loadPortal(true)
          },
          {
            label: 'Appearance',
            href: '/appearance',
            active: currentPath === '/appearance',
            shortcut: 'g t'
          }
        ]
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
        label: 'Refresh catalog',
        hint: 'Authentik sync',
        shortcut: 'r',
        onRun: () => void loadPortal(true)
      },
      {
        label: density === 'compact' ? 'Switch to Grid view' : 'Switch to Table view',
        shortcut: 'v',
        onRun: () => toggleDensity()
      },
      {
        label: 'Appearance & themes',
        shortcut: 'g t',
        onRun: () => void goto('/appearance')
      }
    ];

    if (me?.widgets.keto.enabled && me.widgets.keto.publicUrl) {
      const ketoUrl = me.widgets.keto.publicUrl;
      actions.push({
        label: 'Open Keto Workspaces',
        hint: ketoUrl,
        onRun: () => {
          window.open(ketoUrl, '_blank', 'noopener,noreferrer');
        }
      });
    }

    if (me?.authMode === 'oidc') {
      actions.push({
        label: 'Sign out',
        onRun: () => void handleLogout()
      });
    }

    return [
      { title: 'Applications', items: appItems },
      { title: 'Actions', items: actions }
    ];
  });

  const statusLeft = $derived.by<StatusLineSegment[]>(() => {
    const segs: StatusLineSegment[] = [
      { text: '1:portal', active: currentPath === '/', href: '/' },
      { text: '2:appearance', active: currentPath === '/appearance', href: '/appearance' }
    ];
    if (me?.widgets.keto.enabled) {
      segs.push({ text: '3:keto', href: me.widgets.keto.publicUrl || undefined });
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

  async function handleLogout(): Promise<void> {
    try {
      const res = await autolandApi.logout();
      window.location.href = res.endSessionUrl || '/auth/login';
    } catch {
      window.location.href = '/auth/login';
    }
  }
</script>

<KronosShell
  appId="autoland"
  appName={me?.portal.title || 'autoland'}
  appSub={me?.portal.subtitle || 'portal'}
  {apps}
  {navGroups}
  {commandGroups}
  principal={shellPrincipal}
  settingsHref="/appearance"
  {statusLeft}
  {statusRight}
>
  {#snippet sidebarFooter()}
    {#if me}
      <div class="user-box">
        <UserRow
          name={me.principal.username}
          email={me.principal.email ?? undefined}
          onclick={() => void goto('/appearance')}
        />
        <div class="user-meta">
          {#if me.principal.isAdmin}
            <Status tone="info" quiet>Admin</Status>
          {/if}
          {#if me.authMode === 'oidc'}
            <Button size="sm" variant="ghost" onclick={handleLogout}>Sign out</Button>
          {/if}
        </div>
      </div>
    {:else}
      <div class="user-box">
        <Status tone="warning">Not signed in</Status>
        <Button href="/auth/login" size="sm" variant="primary" block>
          Sign in with Authentik
        </Button>
      </div>
    {/if}
  {/snippet}

  {@render children()}
</KronosShell>

<style>
  .user-box {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .user-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 10px;
  }
</style>
