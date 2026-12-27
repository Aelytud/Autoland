<script lang="ts">
  /** What another app of this domain has for this person, read with their own session there. */
  import { CopyValue, EnergyFlow, SessionRow, formatWatts, matchBrandIcon, type EnergyPart } from '@aelytud/kronos-ui';
  import { portalApi } from '$lib/api/portal.js';
  import { getSettings } from '$lib/state/portal.svelte.js';
  import { session } from '$lib/state/session.svelte.js';
  import type { KetoWorkspaceSummary, PortalApp } from '$lib/types/portal.js';
  import { flag, str } from './catalog.js';
  import { NotAllowed, SignInNeeded, askApp, live } from './live.svelte.js';
  import Loading from './Loading.svelte';
  import State from './State.svelte';

  type Kind = 'halcyon' | 'homemanager' | 'acheron' | 'keto';
  interface Props {
    app: PortalApp;
    kind: Kind;
    config: Record<string, unknown>;
    look: string;
    /** Whether the health check reaches the app: then it is up, but does not let this page read. */
    isUp: boolean;
    target?: string;
    sample?: boolean;
  }
  let { app, kind, config, look, isUp, target, sample = false }: Props = $props();
  const rel = $derived(target ? 'noopener noreferrer' : undefined);

  interface Port { name: string; exposure: string; externalIp?: string | null; externalPort?: number | null; port: number }
  interface GameServer { id: string; name: string; status: string; templateSlug: string; ports: Port[]; dnsFqdn?: string | null; dnsSrvService?: string | null }
  interface Flow { solarW: number; homeW: number; gridImportW: number; gridExportW: number; batteryChargeW: number; batteryDischargeW: number; batterySocPct: number | null; hasBattery: boolean; hasSolar: boolean; hasGridMeter: boolean; metered: boolean }
  interface Energy { flow: Flow; totals: { homeKwh: number; solarKwh: number; gridImportKwh: number; gridExportKwh: number; selfSufficiencyPct: number }; buckets: { label: string; tip: string; homeKwh: number }[]; byDevice: { entityId: string; name: string; powerW: number }[] }
  interface Watch { titleId: string; kind: string; videoId: string; season: number | null; episode: number | null; name: string; episodeName: string | null; poster: string | null; background: string | null; positionSecs: number; durationSecs: number }
  interface Workspace { name: string; spec?: { templateRef?: string; desiredState?: string }; status?: { phase?: string; idleShutdownAt?: string | null }; template?: { displayName?: string }; streamUrl?: string }
  interface Template { name: string; spec: { displayName: string; category: string; sortOrder: number } }

  // --- Loading ------------------------------------------------------------------------------
  const PATHS: Record<Kind, string> = { halcyon: '/api/v1/servers', homemanager: '/api/v1/energy?range=day', acheron: '/api/v1/home', keto: '/api/v1/workspaces' };
  /** Workspaces come through the server where it is set up that way. */
  const isProxied = $derived.by(() => {
    const keto = getSettings()?.widgets.keto;
    return kind === 'keto' && Boolean(keto?.enabled && keto.mode === 'server_proxy');
  });
  const toSummary = (w: Workspace): KetoWorkspaceSummary => ({ name: w.name, templateRef: w.spec?.templateRef ?? '', displayName: w.template?.displayName || w.spec?.templateRef || w.name, icon: null, phase: w.status?.phase ?? 'Pending', desiredState: w.spec?.desiredState ?? 'Running', streamUrl: w.streamUrl ?? '', idleShutdownAt: w.status?.idleShutdownAt ?? null });
  const isStart = $derived(kind === 'keto' && look === 'start');
  let templates = $state.raw<Template[]>([]);
  async function load(): Promise<unknown> {
    if (isStart) {
      const [offered, mine] = await Promise.all([askApp<Template[]>(app.launchUrl, '/api/v1/templates'), askApp<Workspace[]>(app.launchUrl, PATHS.keto)]);
      templates = offered.toSorted((a, b) => a.spec.sortOrder - b.spec.sortOrder);
      return mine.map(toSummary);
    }
    if (isProxied) {
      const answer = await portalApi.getKetoWidget();
      if (!answer.available) throw new Error('unavailable');
      return answer.workspaces;
    }
    const answer = await askApp<unknown>(app.launchUrl, PATHS[kind]);
    return kind === 'keto' ? (answer as Workspace[]).map(toSummary) : answer;
  }
  const answer = live<unknown>(() => (sample ? null : `${kind} ${app.launchUrl} ${isProxied} ${isStart}`), load, 30_000);

  // --- Made up, for the list of widgets --------------------------------------------------------
  const port = (n: number): Port => ({ name: 'game', exposure: 'loadbalancer', externalIp: '192.0.2.10', externalPort: n, port: n });
  const film = (i: number, name: string, done: number, episode: number | null = null): Watch => ({ titleId: `t${i}`, kind: episode ? 'series' : 'movie', videoId: `v${i}`, season: episode && 2, episode, name, episodeName: null, poster: `/images/${['stars', 'forest', 'ocean', 'peaks'][i]}-sm.jpg`, background: null, positionSecs: done, durationSecs: 100 });
  const space = (name: string, slug: string): KetoWorkspaceSummary => ({ name: slug, templateRef: slug, displayName: name, icon: null, phase: 'Ready', desiredState: 'Running', streamUrl: '', idleShutdownAt: null });
  const SAMPLES: Record<Kind, unknown> = {
    halcyon: [
      { id: '1', name: 'Survival', status: 'running', templateSlug: 'minecraft', ports: [port(25565)] },
      { id: '2', name: 'Weekend world', status: 'starting', templateSlug: 'valheim', ports: [] },
      { id: '3', name: 'Creative', status: 'stopped', templateSlug: 'minecraft', ports: [] }
    ] satisfies GameServer[],
    homemanager: {
      flow: { solarW: 2140, homeW: 860, gridImportW: 0, gridExportW: 640, batteryChargeW: 640, batteryDischargeW: 0, batterySocPct: 72, hasBattery: true, hasSolar: true, hasGridMeter: true, metered: true },
      totals: { homeKwh: 9.4, solarKwh: 14.2, gridImportKwh: 2.1, gridExportKwh: 6.3, selfSufficiencyPct: 78 },
      buckets: [2, 2, 2, 2, 2, 3, 5, 7, 6, 4, 4, 6, 8, 6, 4, 4, 5, 8].map((v, i) => ({ label: String(i), tip: `${i}:00`, homeKwh: v / 10 })),
      byDevice: [{ entityId: 'a', name: 'Kitchen', powerW: 310 }, { entityId: 'b', name: 'Office', powerW: 180 }]
    } satisfies Energy,
    acheron: { rows: [{ id: 'continue', progress: [film(0, 'Night sky', 62), film(1, 'Into the woods', 24, 4), film(2, 'The sea', 80), film(3, 'High up', 12, 1)] }] },
    keto: [space('Desktop', 'ubuntu'), space('Browser', 'firefox')]
  };

  const SAMPLE_TEMPLATES: Template[] = [['ubuntu', 'Desktop', 'Desktop'], ['firefox', 'Browser', 'Browser'], ['game', 'A game', 'Gaming']].map(([name, displayName, category], sortOrder) => ({ name: name!, spec: { displayName: displayName!, category: category!, sortOrder } }));

  const data = $derived(sample ? SAMPLES[kind] : answer.data);

  // --- Game servers ------------------------------------------------------------------------------
  const STATUS: Record<string, string> = { running: 'Running', starting: 'Starting', stopping: 'Stopping', stopped: 'Asleep', degraded: 'Has a problem', failed: 'Failed', unknown: 'Unknown' };
  const servers = $derived(kind === 'halcyon' && Array.isArray(data) ? [...(data as GameServer[])].sort((a, b) => Number(a.status === 'stopped') - Number(b.status === 'stopped') || a.name.localeCompare(b.name)) : []);
  const running = $derived(servers.filter((s) => s.status === 'running'));
  const listed = $derived(flag(config, 'onlyRunning') ? servers.filter((s) => s.status !== 'stopped') : servers);
  /** What players type: the name without its port where a SRV record knows it. */
  function address(s: GameServer): string {
    const p = s.ports.find((x) => x.exposure === 'loadbalancer') ?? s.ports.find((x) => x.externalIp);
    if (s.dnsFqdn && (s.dnsSrvService || !p)) return s.dnsFqdn;
    const host = s.dnsFqdn || p?.externalIp;
    return host && p ? `${host}:${p.externalPort ?? p.port}` : '';
  }

  // --- Power -----------------------------------------------------------------------------------------
  const energy = $derived(kind === 'homemanager' && data ? (data as Energy) : null);
  const flow = $derived(energy?.flow ?? null);
  const isMetered = $derived(Boolean(flow && (flow.metered || flow.hasSolar || flow.hasGridMeter)));
  const figures = $derived(
    flow
      ? [
          { label: 'Home', value: formatWatts(flow.homeW) },
          ...(flow.hasSolar ? [{ label: 'Solar', value: formatWatts(flow.solarW) }] : []),
          ...(flow.hasBattery ? [{ label: flow.batteryChargeW > 0 ? 'Battery, charging' : flow.batteryDischargeW > 0 ? 'Battery, in use' : 'Battery', value: flow.batterySocPct === null ? formatWatts(flow.batteryDischargeW || flow.batteryChargeW) : `${Math.round(flow.batterySocPct)} %` }] : []),
          ...(flow.hasGridMeter ? [flow.gridExportW > 0 ? { label: 'To the grid', value: formatWatts(flow.gridExportW) } : { label: 'From the grid', value: formatWatts(flow.gridImportW) }] : [])
        ]
      : []
  );
  const kwh = (v: number) => `${v < 10 ? v.toFixed(1) : Math.round(v)} kWh`;
  const peak = $derived(Math.max(0.001, ...(energy?.buckets ?? []).map((b) => b.homeKwh)));
  let flowHeight = $state(0);
  const parts = $derived.by((): { sources: EnergyPart[]; uses: EnergyPart[] } => {
    if (!flow || !energy) return { sources: [], uses: [] };
    const others = 1 + Number(flow.batteryChargeW > 0) + Number(flow.gridExportW > 0);
    const devices = [...energy.byDevice].filter((d) => d.powerW > 0).sort((a, b) => b.powerW - a.powerW).slice(0, Math.max(0, Math.floor(flowHeight / 64) - others));
    const rest = Math.max(0, flow.homeW - devices.reduce((sum, d) => sum + d.powerW, 0));
    const level = flow.batterySocPct;
    return {
      sources: [
        ...(flow.hasSolar ? [{ id: 'solar', name: 'Solar', watts: flow.solarW, kind: 'solar' as const }] : []),
        ...(flow.batteryDischargeW > 0 ? [{ id: 'battery', name: 'Battery', watts: flow.batteryDischargeW, kind: 'battery' as const, level }] : []),
        ...(flow.gridExportW > 0 ? [] : [{ id: 'grid', name: 'Grid', watts: flow.gridImportW, kind: 'grid' as const }])
      ],
      uses: [
        ...devices.map((d) => ({ id: d.entityId, name: d.name, watts: d.powerW, kind: 'use' as const })),
        ...(rest > 1 || !devices.length ? [{ id: 'rest', name: devices.length ? 'Everything else' : 'Home', watts: rest, kind: 'rest' as const }] : []),
        ...(flow.batteryChargeW > 0 ? [{ id: 'charge', name: 'Battery', watts: flow.batteryChargeW, kind: 'battery' as const, level }] : []),
        ...(flow.gridExportW > 0 ? [{ id: 'export', name: 'To the grid', watts: flow.gridExportW, kind: 'grid' as const }] : [])
      ]
    };
  });

  // --- Films -------------------------------------------------------------------------------------------
  const watching = $derived(kind === 'acheron' && data ? ((data as { rows?: { id: string; progress: Watch[] }[] }).rows?.find((r) => r.id === 'continue')?.progress ?? []) : []);
  const seen = (w: Watch) => Math.min(100, (w.positionSecs / Math.max(1, w.durationSecs)) * 100);
  const left = (w: Watch) => {
    const minutes = Math.max(1, Math.round((w.durationSecs - w.positionSecs) / 60));
    return minutes >= 60 ? `${Math.floor(minutes / 60)} h ${minutes % 60} min left` : `${minutes} min left`;
  };
  const part = (w: Watch) => (w.season !== null && w.episode !== null ? `S${w.season} E${w.episode}` : '');
  const filmPage = (w: Watch) => new URL(`/title/${w.kind}/${encodeURIComponent(w.titleId)}`, app.launchUrl).href;
  const poster = (path: string) => (sample ? path : new URL(path, app.launchUrl).href);
  let broken = $state<Record<string, true>>({});

  // --- Workspaces ---------------------------------------------------------------------------------------
  const spaces = $derived(kind === 'keto' && Array.isArray(data) ? (data as KetoWorkspaceSummary[]) : []);
  const open = $derived(spaces.filter((w) => w.desiredState !== 'Stopped'));
  const shownSpaces = $derived(flag(config, 'stopped') ? [...open, ...spaces.filter((w) => w.desiredState === 'Stopped')] : open);
  const offered = $derived.by(() => {
    const all = sample ? SAMPLE_TEMPLATES : templates;
    const offer = str(config, 'offer', 'all');
    return all
      .filter((t) => offer === 'all' || (t.spec.category.toLowerCase() === 'gaming') === (offer === 'games'))
      .map((t) => ({ ...t, open: open.find((w) => w.templateRef === t.name) }));
  });
  const PHASES: Record<string, string> = { Ready: 'Running', Pending: 'Waiting', PullingImage: 'Downloading', Starting: 'Starting', Stopping: 'Stopping', Stopped: 'Stopped', Failed: 'Failed' };

  // --- Without an answer ----------------------------------------------------------------------------------
  const problem = $derived.by(() => {
    if (!answer.error) return null;
    if (answer.error instanceof SignInNeeded) return { text: `Sign in to ${app.name} once, then it shows up here.`, action: 'Sign in', href: app.launchUrl };
    if (answer.error instanceof NotAllowed) return { text: `You may not see this in ${app.name}.` };
    if (!isUp || isProxied) return { text: `${app.name} does not answer.`, action: 'Try again' };
    // It works, so the browser must have been kept from reading it.
    return session.isAdmin ? { text: `${app.name} does not let this page read from it. Add ${location.origin} to server.cors_allowed_origins there.` } : { text: `${app.name} is not connected to this page yet. An admin can set that up.` };
  });
</script>

{#if data}
  {#if kind === 'halcyon' && look === 'summary'}
    <div class="se-sum"><p class="w-big">{running.length}<small>of {servers.length} running</small></p><p>{running.map((s) => s.name).join(', ') || (servers.length ? 'All of them are asleep.' : 'No game servers yet.')}</p></div>
  {:else if kind === 'halcyon'}
    <ul class="w-list">
      {#each listed as s (s.id)}
        {@const to = flag(config, 'address', true) && s.status === 'running' ? address(s) : ''}
        <li class="se-server">
          <a class="w-row" href={new URL(`/servers/${s.id}`, app.launchUrl).href} {target} {rel}><span class="w-name">{s.name}</span><span class="se-state is-{s.status}">{STATUS[s.status] ?? s.status}</span></a>
          {#if to}<span class="se-address"><CopyValue value={to} /></span>{/if}
        </li>
      {:else}
        <li><State text={servers.length ? 'All game servers are asleep.' : 'No game servers yet.'} action="Open {app.name}" href={app.launchUrl} {target} /></li>
      {/each}
    </ul>
  {:else if kind === 'homemanager'}
    {#if !isMetered || !flow || !energy}
      <State text="{app.name} has no power meter yet." action="Open {app.name}" href={app.launchUrl} {target} />
    {:else if look === 'flow'}
      <div class="se-flow" bind:clientHeight={flowHeight}><EnergyFlow {...parts} fit={Math.max(140, flowHeight)} /></div>
    {:else if look === 'today'}
      <div class="se-today">
        <dl class="se-figures"><div><dt>Used today</dt><dd>{kwh(energy.totals.homeKwh)}</dd></div>{#if flow.hasSolar}<div><dt>Solar today</dt><dd>{kwh(energy.totals.solarKwh)}</dd></div>{:else}<div><dt>Right now</dt><dd>{formatWatts(flow.homeW)}</dd></div>{/if}</dl>
        <div class="se-bars" role="img" aria-label="Power used through the day">{#each energy.buckets as b, i (i)}<span title="{b.tip}: {b.homeKwh.toFixed(2)} kWh"><i style:height="{(b.homeKwh / peak) * 100}%"></i></span>{/each}</div>
      </div>
    {:else}
      <dl class="se-figures is-now">{#each figures as f (f.label)}<div><dt>{f.label}</dt><dd>{f.value}</dd></div>{/each}</dl>
    {/if}
  {:else if kind === 'acheron'}
    {#if !watching.length}
      <State text="Nothing started. What you watch shows up here." action="Open {app.name}" href={app.launchUrl} {target} />
    {:else if look === 'list'}
      <ul class="w-list">
        {#each watching as w (w.videoId)}
          <li><a class="se-film" href={filmPage(w)} {target} {rel}><span class="w-name">{w.name}</span><span class="w-side">{[part(w), left(w)].filter(Boolean).join(', ')}</span><span class="se-done"><i style:width="{seen(w)}%"></i></span></a></li>
        {/each}
      </ul>
    {:else}
      <ul class="se-posters">
        {#each watching as w (w.videoId)}
          <li>
            <a href={filmPage(w)} {target} {rel} title={w.name}>
              <span class="se-poster">{#if w.poster && !broken[w.poster]}<img src={poster(w.poster)} alt="" loading="lazy" onerror={() => (broken[w.poster!] = true)} />{:else}{w.name}{/if}<span class="se-done"><i style:width="{seen(w)}%"></i></span></span>
              <span class="w-name">{w.name}</span>
              <span class="w-side">{part(w) || left(w)}</span>
            </a>
          </li>
        {/each}
      </ul>
    {/if}
  {:else if look === 'summary'}
    <div class="se-sum"><p class="w-big">{open.length}<small>{open.length === 1 ? 'workspace' : 'workspaces'} running</small></p><p>{open.map((w) => w.displayName).join(', ') || 'Nothing is running.'}</p></div>
  {:else if isStart}
    <div class="se-spaces">
      {#each offered as t (t.name)}
        <SessionRow
          title={t.spec.displayName}
          icon={matchBrandIcon({ name: t.spec.displayName, slug: t.name })}
          fallbackIcon={t.spec.category.toLowerCase() === 'gaming' ? 'gamepad' : 'window'}
          meta={t.open ? (PHASES[t.open.phase] ?? t.open.phase) : ''}
          busy={t.open !== undefined && ['Pending', 'PullingImage', 'Starting', 'Stopping'].includes(t.open.phase)}
          bad={t.open?.phase === 'Failed'}
          action={t.open ? 'Open' : 'Start'}
          href={new URL(t.open ? t.open.streamUrl || `/workspace/${encodeURIComponent(t.open.name)}` : `/?start=${encodeURIComponent(t.name)}`, app.launchUrl).href}
          external={Boolean(target)}
        />
      {:else}
        <State text="There is nothing here you may start." action="Open {app.name}" href={app.launchUrl} {target} />
      {/each}
    </div>
  {:else if !shownSpaces.length}
    <State text="Nothing is running." action="Open {app.name}" href={app.launchUrl} {target} />
  {:else}
    <div class="se-spaces">
      {#each shownSpaces as w (w.name)}
        <SessionRow
          title={w.displayName}
          icon={matchBrandIcon({ name: w.displayName, slug: w.templateRef })}
          meta={PHASES[w.phase] ?? w.phase}
          busy={['Pending', 'PullingImage', 'Starting', 'Stopping'].includes(w.phase) && w.desiredState !== 'Stopped'}
          bad={w.phase === 'Failed'}
          off={w.desiredState === 'Stopped'}
          href={new URL(w.streamUrl || `/workspace/${encodeURIComponent(w.name)}`, app.launchUrl).href}
          external={Boolean(target)}
        />
      {/each}
    </div>
  {/if}
{:else if problem}
  <State {...problem} target={problem.href ? target : undefined} onclick={() => answer.retry()} />
{:else}
  <Loading shape={look === 'summary' ? 'big' : kind === 'acheron' && look === 'posters' ? 'posters' : kind === 'homemanager' ? 'figures' : 'rows'} />
{/if}

<style>
  dl, ul, p { margin: 0; padding: 0; }
  ul { list-style: none; }
  .se-sum { display: flex; flex-direction: column; gap: var(--space-1); }
  .se-sum p:last-child { font-size: 14px; line-height: 20px; color: var(--ink-muted); }
  .se-state { flex: none; font-size: 13px; color: var(--ink-muted); }
  .se-state.is-running { color: var(--success); }
  .se-state:is(.is-failed, .is-degraded) { color: var(--danger); }
  .se-state:is(.is-starting, .is-stopping) { color: var(--ink); }
  .se-address { display: block; margin-top: calc(-1 * var(--space-2)); padding-bottom: var(--space-2); font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .se-figures { display: grid; grid-template-columns: repeat(auto-fit, minmax(116px, 1fr)); gap: var(--space-3) var(--space-4); }
  .se-figures.is-now { height: 100%; align-content: space-evenly; overflow: hidden; }
  dt { font-size: 13px; line-height: 18px; color: var(--ink-muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  dd { margin: 0; font-size: clamp(20px, min(13cqh, 8cqw), 40px); line-height: 1.27; font-weight: 600; letter-spacing: -0.01em; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .se-today { display: flex; flex-direction: column; gap: var(--space-4); height: 100%; }
  .se-bars { flex: 1; display: flex; align-items: stretch; gap: 2px; min-height: 0; border-bottom: 1px solid var(--line-strong); }
  .se-bars span { flex: 1; display: flex; align-items: flex-end; }
  .se-bars i { width: 100%; min-height: 1px; border-radius: 2px 2px 0 0; background: var(--data-1); }
  .se-bars span:hover i { background: var(--ink); }
  .se-flow { height: 100%; overflow: hidden; }
  .se-film { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: baseline; gap: var(--space-2) var(--space-3); padding: var(--space-2) 0; color: var(--ink); font-size: 14px; line-height: 20px; text-decoration: none; }
  .se-film:hover .w-name { text-decoration: underline; text-underline-offset: 3px; }
  .se-done { grid-column: 1 / -1; display: block; height: 3px; border-radius: 2px; background: var(--data-track); overflow: hidden; }
  .se-done i { display: block; height: 100%; background: var(--accent); }
  .se-posters { container-type: size; display: flex; gap: var(--space-3); height: 100%; overflow: auto hidden; scrollbar-width: thin; }
  .se-posters li { flex: none; width: calc((100cqh - 42px) / 1.5); min-width: 60px; }
  .se-posters a { display: flex; flex-direction: column; color: var(--ink); font-size: 13px; line-height: 18px; text-decoration: none; }
  .se-posters a:hover .w-name { text-decoration: underline; text-underline-offset: 3px; }
  .se-posters a:focus-visible, .se-film:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; border-radius: var(--radius-sm); }
  .se-poster { position: relative; display: grid; place-items: center; aspect-ratio: 2 / 3; margin-bottom: var(--space-2); border-radius: var(--radius-sm); background: var(--bg-200); font-size: 12px; line-height: 16px; text-align: center; color: var(--ink-muted); overflow: hidden; }
  .se-poster img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .se-poster .se-done { position: absolute; inset: auto 0 0; border-radius: 0; background: rgb(0 0 0 / 0.55); }
  .se-spaces { height: 100%; margin: 0 calc(-1 * var(--space-2)); overflow: auto; }
</style>
