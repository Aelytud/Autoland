<script lang="ts">
  import {
    Button,
    Callout,
    CopyValue,
    EmptyState,
    ErrorState,
    Icon,
    Input,
    Inspector,
    LoadingBar,
    PageHeader,
    Skeleton,
    Status,
    Table,
    getKronosTheme,
    registerHotkey,
    type MetaItem,
    type TableColumn,
    type Tone
  } from '@aelytud/kronos-ui';
  import AppCard from '$lib/components/AppCard.svelte';
  import { session } from '$lib/state/session.svelte.js';
  import GreetingBar from '$lib/components/GreetingBar.svelte';
  import KetoWidget from '$lib/components/KetoWidget.svelte';
  import {
    getDensity,
    getSettings,
    getPinnedIds,
    getPortalError,
    getPortalState,
    getRecentIds,
    getSelectedGroup,
    isPinned,
    isPortalLoading,
    isPortalRefreshing,
    loadPortal,
    recordLaunch,
    setSelectedGroup,
    toggleDensity,
    togglePin
  } from '$lib/state/portal.svelte.js';
  import type { PortalApp, TargetHealth } from '$lib/types/portal.js';

  let filterQuery = $state('');
  let selectedAppId = $state<string | null>(null);
  let brokenIcons = $state<Record<string, boolean>>({});

  const settings = $derived(getSettings());
  const portal = $derived(getPortalState());
  const selectedGroup = $derived(getSelectedGroup());
  const loading = $derived(isPortalLoading());
  const refreshing = $derived(isPortalRefreshing());
  const error = $derived(getPortalError());
  const pinnedIds = $derived(getPinnedIds());
  const recentIds = $derived(getRecentIds());
  const density = $derived(getDensity());
  const activeTheme = $derived(getKronosTheme());
  const isDark = $derived(
    activeTheme !== 'light'
  );
  const canRead = $derived(session.isAdmin || session.can('apps.read'));
  const canRefresh = $derived(session.isAdmin || session.can('apps.refresh'));
  const autolandGroups = $derived(
    (session.user?.groups ?? []).filter((g) => g.startsWith('grp-autoland-'))
  );

  $effect(() => {
    void isDark;
    brokenIcons = {};
  });

  const apps = $derived(portal?.apps ?? []);
  const healthMap = $derived(portal?.health ?? {});
  const healthEnabled = $derived(portal?.healthEnabled ?? false);

  const pinnedApps = $derived(
    pinnedIds
      .map((id) => apps.find((a) => a.id === id))
      .filter((a): a is PortalApp => Boolean(a))
  );

  const recentApps = $derived(
    recentIds
      .map((id) => apps.find((a) => a.id === id))
      .filter((a): a is PortalApp => Boolean(a))
      .slice(0, 6)
  );

  const healthStats = $derived.by(() => {
    let healthyCount = 0;
    let probedCount = 0;
    for (const app of apps) {
      if (app.probeDisabled || !healthEnabled) continue;
      probedCount += 1;
      const st = healthMap[app.id]?.state;
      if (st === 'up' || st === 'degraded') healthyCount += 1;
    }
    return { healthyCount, probedCount };
  });

  const filteredApps = $derived.by(() => {
    const q = filterQuery.trim().toLowerCase();
    return apps.filter((app) => {
      if (selectedGroup === 'Pinned' && !isPinned(app.id)) return false;
      if (selectedGroup !== 'All' && selectedGroup !== 'Pinned' && app.group !== selectedGroup) {
        return false;
      }
      if (!q) return true;
      return (
        app.name.toLowerCase().includes(q) ||
        app.slug.toLowerCase().includes(q) ||
        app.group.toLowerCase().includes(q) ||
        (app.description || '').toLowerCase().includes(q) ||
        (app.publisher || '').toLowerCase().includes(q) ||
        app.tags.some((t) => t.toLowerCase().includes(q))
      );
    });
  });

  const groupedSections = $derived.by(() => {
    const groupMeta = new Map((portal?.groups ?? []).map((g) => [g.name, g]));
    const sections = new Map<string, PortalApp[]>();
    for (const app of filteredApps) {
      const existing = sections.get(app.group) ?? [];
      existing.push(app);
      sections.set(app.group, existing);
    }
    return Array.from(sections.entries()).map(([name, items]) => ({
      name,
      title: groupMeta.get(name)?.title || name,
      items
    }));
  });

  const selectedApp = $derived(apps.find((a) => a.id === selectedAppId) ?? null);

  function healthTone(state?: TargetHealth['state']): Tone | undefined {
    if (state === 'up') return 'success';
    if (state === 'degraded') return 'warning';
    if (state === 'down') return 'danger';
    return undefined;
  }

  function healthText(app: PortalApp): string {
    if (!healthEnabled || app.probeDisabled) return 'disabled';
    const h = healthMap[app.id];
    if (!h || h.state === 'unknown') return 'pending';
    if (h.latencyMs !== null) return `${h.state} · ${h.latencyMs} ms`;
    return h.state;
  }

  function launchApp(app: PortalApp, forceNewTab = false): void {
    recordLaunch(app.id);
    if (forceNewTab || app.openInNewTab) {
      window.open(app.launchUrl, '_blank', 'noopener,noreferrer');
    } else {
      window.location.href = app.launchUrl;
    }
  }

  type AppRow = PortalApp & Record<string, unknown>;

  const tableColumns: TableColumn<AppRow>[] = [
    { key: 'name', label: 'Application', sortable: true, render: nameCell },
    { key: 'group', label: 'Group', sortable: true, muted: true },
    {
      key: 'status',
      label: 'Health',
      sortable: true,
      sortValue: (r) => healthMap[r.id]?.state ?? 'unknown',
      render: statusCell
    },
    { key: 'launchUrl', label: 'Endpoint', mono: true, muted: true }
  ];

  const headerMeta = $derived.by<MetaItem[]>(() => {
    const items: MetaItem[] = [
      { value: apps.length, label: 'apps' },
      { value: portal?.groups.length ?? 0, label: 'groups' }
    ];
    if (healthStats.probedCount > 0) {
      items.push({
        value: `${healthStats.healthyCount}/${healthStats.probedCount}`,
        label: 'healthy',
        tone: healthStats.healthyCount === healthStats.probedCount ? 'success' : 'warning'
      });
    }
    return items;
  });

  function moveSelection(delta: number): void {
    const list = filteredApps;
    if (!list.length) return;
    const idx = list.findIndex((a) => a.id === selectedAppId);
    const nextIdx = idx < 0 ? 0 : (idx + delta + list.length) % list.length;
    selectedAppId = list[nextIdx]?.id ?? null;
  }

  $effect(() => {
    const unsubs = [
      registerHotkey('j', () => moveSelection(1), {
        label: 'Next application',
        group: 'Navigation'
      }),
      registerHotkey('k', () => moveSelection(-1), {
        label: 'Previous application',
        group: 'Navigation'
      }),
      registerHotkey(
        'enter',
        () => {
          if (selectedApp) launchApp(selectedApp);
        },
        {
          label: 'Open selected app',
          group: 'Actions',
          when: () => Boolean(selectedApp)
        }
      ),
      registerHotkey('r', () => void loadPortal(true), {
        label: 'Refresh catalog',
        group: 'Actions',
        when: () => canRefresh
      }),
      registerHotkey('v', () => toggleDensity(), {
        label: 'Toggle Table / Grid',
        group: 'Actions'
      }),
      registerHotkey(
        'esc',
        () => {
          selectedAppId = null;
        },
        {
          when: () => Boolean(selectedAppId)
        }
      )
    ];
    return () => {
      for (const off of unsubs) off();
    };
  });
</script>

{#snippet nameCell(row: AppRow)}
  <div style="display: flex; align-items: center; gap: 8px">
    <span class="e-app-glyph">
      {#if row.iconUrl && !brokenIcons[row.id]}
        <img
          src={`${row.iconUrl}?theme=${isDark ? 'dark' : 'light'}`}
          alt={row.name}
          loading="lazy"
          onerror={() => {
            brokenIcons = { ...brokenIcons, [row.id]: true };
          }}
        />
      {:else}
        <Icon name="external" />
      {/if}
    </span>
    <a
      href={row.launchUrl}
      target={row.openInNewTab ? '_blank' : undefined}
      rel={row.openInNewTab ? 'noopener noreferrer' : undefined}
      style="font-weight: 500; text-decoration: none"
      onclick={(ev) => {
        ev.stopPropagation();
        recordLaunch(row.id);
      }}
    >
      {row.name}
    </a>
    {#if row.badge}
      <span class="u-muted" style="font-size: 13px">[{row.badge}]</span>
    {/if}
  </div>
{/snippet}

{#snippet statusCell(row: AppRow)}
  {#if healthEnabled && !row.probeDisabled}
    <Status tone={healthTone(healthMap[row.id]?.state)}>
      {healthText(row)}
    </Status>
  {:else}
    <span class="u-muted">—</span>
  {/if}
{/snippet}

<div style="display: flex; flex: 1; min-width: 0; min-height: 0">
  <div class="u-main-col">
    {#if loading || refreshing}
      <LoadingBar />
    {/if}

    {#if loading}
      <div class="u-main-body">
        <Skeleton shape="text" lines={3} />
        <Skeleton shape="block" height="180px" />
      </div>
    {:else if error && !settings}
      <div class="u-main-body">
        <ErrorState
          title="Failed to load portal"
          description={error}
          backdrop="grain"
          onretry={() => void loadPortal(false)}
        />
      </div>
    {:else if settings}
      <PageHeader
        title={selectedGroup === 'All' ? settings.portal.title : selectedGroup}
        description={settings.portal.subtitle}
        meta={headerMeta}
      >
        {#snippet actions()}
          <Button variant="ghost" size="sm" shortcut="v" onclick={toggleDensity}>
            {density === 'compact' ? 'Grid' : 'Table'}
          </Button>
          <Button
            variant="secondary"
            size="sm"
            icon="refresh"
            loading={refreshing}
            disabled={!canRefresh}
            onclick={() => void loadPortal(true)}
          >
            Refresh
          </Button>
          <Button
            variant="primary"
            size="sm"
            icon="search"
            onclick={() => window.dispatchEvent(new Event('kronos:command'))}
          >
            Command
          </Button>
        {/snippet}
      </PageHeader>

      <div class="u-main-body">
        {#if session.user && !canRead}
          <Callout tone="warning" word="No permissions">
            Your account does not currently have the <span class="u-mono">apps.read</span> permission.
            {#if autolandGroups.length > 0}
              Your Authentik groups (<span class="u-mono">{autolandGroups.join(', ')}</span>) were discovered and can be granted access in <span class="u-mono">Access & permissions</span>.
            {:else}
              Ask an administrator to add you to <span class="u-mono">grp-autoland-access</span> or another <span class="u-mono">grp-autoland-*</span> group in Authentik.
            {/if}
          </Callout>
        {/if}

        {#if settings.widgets.greetingEnabled}
          <GreetingBar
            username={session.name}
            clockFormat={settings.widgets.clockFormat}
            showStatsSummary={settings.widgets.showStatsSummary}
            appCount={apps.length}
            healthyCount={healthStats.healthyCount}
            probedCount={healthStats.probedCount}
          />
        {/if}

        {#if error}
          <Callout tone="danger" word="Error">
            {error}
            {#snippet action()}
              <Button size="sm" variant="ghost" onclick={() => void loadPortal(true)}>Retry</Button>
            {/snippet}
          </Callout>
        {/if}

        {#if settings.widgets.keto.enabled}
          <KetoWidget meta={settings.widgets.keto} />
        {/if}

        {#if recentApps.length > 0 && selectedGroup === 'All' && !filterQuery.trim()}
          <section>
            <h2 class="e-group-title">
              <span>Recently launched</span>
              <span class="e-group-count">{recentApps.length}</span>
            </h2>
            <div class="e-inline-list">
              {#each recentApps as app (`recent-${app.id}`)}
                <a
                  href={app.launchUrl}
                  target={app.openInNewTab ? '_blank' : undefined}
                  rel={app.openInNewTab ? 'noopener noreferrer' : undefined}
                  class="e-chip-link"
                  onclick={() => recordLaunch(app.id)}
                >
                  {#if healthEnabled && !app.probeDisabled}
                    <Status tone={healthTone(healthMap[app.id]?.state)}>{app.name}</Status>
                  {:else}
                    <span>{app.name}</span>
                  {/if}
                  <Icon name="external" />
                </a>
              {/each}
            </div>
          </section>
        {/if}

        <div class="u-toolbar" style="flex-wrap: wrap; gap: 10px">
          <Input
            bind:value={filterQuery}
            icon="search"
            placeholder="Filter applications"
            hotkey="/"
          />
          <div class="e-group-pills" role="tablist" aria-label="Filter by group">
            <button
              type="button"
              class={['e-group-pill', selectedGroup === 'All' && 'is-active'].filter(Boolean).join(' ')}
              onclick={() => setSelectedGroup('All')}
            >
              All ({apps.length})
            </button>
            {#if pinnedApps.length > 0}
              <button
                type="button"
                class={['e-group-pill', selectedGroup === 'Pinned' && 'is-active'].filter(Boolean).join(' ')}
                onclick={() => setSelectedGroup('Pinned')}
              >
                Pinned ({pinnedApps.length})
              </button>
            {/if}
            {#each portal?.groups ?? [] as grp (grp.name)}
              <button
                type="button"
                class={['e-group-pill', selectedGroup === grp.name && 'is-active'].filter(Boolean).join(' ')}
                onclick={() => setSelectedGroup(grp.name)}
              >
                {grp.title || grp.name}
              </button>
            {/each}
          </div>
          <span class="u-spacer"></span>
          <span class="u-muted u-num" style="font-size: 13px">
            {filteredApps.length} shown
          </span>
        </div>

        {#if filteredApps.length === 0}
          <EmptyState
            title="No applications"
            description="No applications match the active filter or your Authentik permissions."
            backdrop="contours"
          >
            {#snippet action()}
              {#if filterQuery || selectedGroup !== 'All'}
                <Button
                  size="sm"
                  onclick={() => {
                    filterQuery = '';
                    setSelectedGroup('All');
                  }}
                >
                  Reset filter
                </Button>
              {/if}
            {/snippet}
          </EmptyState>
        {:else if density === 'compact'}
          <Table
            columns={tableColumns}
            rows={filteredApps as AppRow[]}
            selected={selectedAppId}
            dense={true}
            onrowclick={(row) => {
              selectedAppId = row.id;
            }}
          >
            {#snippet rowActions(row)}
              <div style="display: inline-flex; gap: 4px">
                <Button
                  variant="ghost"
                  size="sm"
                  icon={isPinned(row.id) ? 'check' : 'plus'}
                  tooltip={isPinned(row.id) ? 'Unpin' : 'Pin'}
                  onclick={() => togglePin(row.id)}
                />
                <Button
                  variant="ghost"
                  size="sm"
                  icon="external"
                  tooltip="Open"
                  onclick={() => launchApp(row, true)}
                />
              </div>
            {/snippet}
          </Table>
        {:else}
          <div style="display: flex; flex-direction: column; gap: var(--space-6)">
            {#if pinnedApps.length > 0 && selectedGroup === 'All' && !filterQuery.trim()}
              <section>
                <h2 class="e-group-title">
                  <span>Pinned</span>
                  <span class="e-group-count">{pinnedApps.length}</span>
                </h2>
                <div class="e-app-grid">
                  {#each pinnedApps as app (`pin-${app.id}`)}
                    <AppCard
                      {app}
                      health={healthMap[app.id]}
                      {healthEnabled}
                      pinned={true}
                      selected={selectedAppId === app.id}
                      onselect={(a) => {
                        selectedAppId = a.id;
                      }}
                      ontogglepin={togglePin}
                      onlaunch={recordLaunch}
                    />
                  {/each}
                </div>
              </section>
            {/if}

            {#each groupedSections as section (section.name)}
              <section>
                <h2 class="e-group-title">
                  <span>{section.title}</span>
                  <span class="e-group-count">{section.items.length}</span>
                </h2>
                <div class="e-app-grid">
                  {#each section.items as app (app.id)}
                    <AppCard
                      {app}
                      health={healthMap[app.id]}
                      {healthEnabled}
                      pinned={isPinned(app.id)}
                      selected={selectedAppId === app.id}
                      onselect={(a) => {
                        selectedAppId = a.id;
                      }}
                      ontogglepin={togglePin}
                      onlaunch={recordLaunch}
                    />
                  {/each}
                </div>
              </section>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>

  {#if selectedApp}
    <Inspector title={selectedApp.name} subtitle={selectedApp.group}>
      {#snippet status()}
        {#if healthEnabled && !selectedApp.probeDisabled}
          <Status tone={healthTone(healthMap[selectedApp.id]?.state)}>
            {healthText(selectedApp)}
          </Status>
        {/if}
      {/snippet}

      {#snippet actions()}
        <Button variant="primary" size="sm" icon="external" onclick={() => launchApp(selectedApp, true)}>
          Launch
        </Button>
        <Button
          variant="secondary"
          size="sm"
          icon={isPinned(selectedApp.id) ? 'check' : 'plus'}
          onclick={() => togglePin(selectedApp.id)}
        >
          {isPinned(selectedApp.id) ? 'Unpin' : 'Pin'}
        </Button>
        <Button variant="ghost" size="sm" icon="x" onclick={() => (selectedAppId = null)} />
      {/snippet}

      <div class="u-inspector-sec">
        <dl class="u-kv">
          <dt>Slug</dt>
          <dd class="is-mono">{selectedApp.slug}</dd>
          <dt>Source</dt>
          <dd>{selectedApp.source}</dd>
          <dt>URL</dt>
          <dd><CopyValue value={selectedApp.launchUrl} mono /></dd>
          {#if selectedApp.publisher}
            <dt>Publisher</dt>
            <dd>{selectedApp.publisher}</dd>
          {/if}
          {#if selectedApp.tags.length}
            <dt>Tags</dt>
            <dd class="is-mono">{selectedApp.tags.join(', ')}</dd>
          {/if}
          {#if healthMap[selectedApp.id]?.httpStatus}
            <dt>HTTP status</dt>
            <dd class="is-mono">{healthMap[selectedApp.id]?.httpStatus}</dd>
          {/if}
          {#if healthMap[selectedApp.id]?.message}
            <dt>Probe note</dt>
            <dd>{healthMap[selectedApp.id]?.message}</dd>
          {/if}
        </dl>
      </div>

      {#if selectedApp.description}
        <div class="u-inspector-sec">
          <div class="u-inspector-sec-title">Description</div>
          <p style="margin: 0; font-size: 13px; color: var(--ink-muted)">
            {selectedApp.description}
          </p>
        </div>
      {/if}
    </Inspector>
  {/if}
</div>
