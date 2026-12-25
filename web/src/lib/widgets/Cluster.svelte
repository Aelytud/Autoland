<script lang="ts">
  import { portalApi } from '$lib/api/portal.js';
  import { getSettings } from '$lib/state/portal.svelte.js';
  import type { Cluster } from '$lib/types/portal.js';
  import { live } from './live.svelte.js';
  import Loading from './Loading.svelte';
  import State from './State.svelte';

  interface Props {
    look: string;
    /** Made up servers, for the list of widgets. */
    sample?: boolean;
  }
  let { look, sample = false }: Props = $props();

  const SAMPLE: Cluster = {
    nodes: [
      { name: 'server-01', ready: true, cpuPct: 23, memoryPct: 61, temperature: 54 },
      { name: 'server-02', ready: true, cpuPct: 8, memoryPct: 34, temperature: 41 },
      { name: 'server-03', ready: false, cpuPct: null, memoryPct: null, temperature: null }
    ],
    storageUsedBytes: 1.4e12,
    storageTotalBytes: 3.8e12,
    alerts: [{ name: 'CertificateExpiresSoon', severity: 'warning', count: 1 }]
  };
  const isSetUp = $derived(sample || (getSettings()?.widgets.available ?? []).includes('cluster'));
  const answer = live<Cluster>(() => (isSetUp && !sample ? 'cluster' : null), () => portalApi.getCluster(), 20_000);
  const data = $derived(sample ? SAMPLE : answer.data);

  const pct = (v: number | null) => (v === null ? '–' : `${Math.round(v)} %`);
  const size = (v: number) => (v >= 1e12 ? `${(v / 1e12).toFixed(1)} TB` : `${Math.round(v / 1e9)} GB`);
  const used = $derived(data?.storageTotalBytes ? ((data.storageUsedBytes ?? 0) / data.storageTotalBytes) * 100 : null);
  const isOn = $derived(data?.nodes.filter((n) => n.ready) ?? []);
  const mean = (list: (number | null)[]) => {
    const known = list.filter((v): v is number => v !== null);
    return known.length ? known.reduce((a, b) => a + b, 0) / known.length : null;
  };
  /** "KubePodCrashLooping" in words. */
  const words = (name: string) => name.replace(/([a-z0-9])([A-Z])/g, '$1 $2').split(' ').map((w, i) => (i && /^[A-Z][a-z]/.test(w) ? w.toLowerCase() : w)).join(' ');
  const isCritical = $derived(data?.alerts.some((a) => a.severity === 'critical') ?? false);
</script>

{#snippet meter(label: string, value: number | null)}
  <span class="cl-m">
    <span>{label}</span><span class="cl-v">{pct(value)}</span>
    <span class="cl-bar" class:is-high={(value ?? 0) >= 90}><i style:width="{Math.min(100, value ?? 0)}%"></i></span>
  </span>
{/snippet}

{#if !isSetUp}
  <State text="Autoland does not know where the metrics are. Set widgets.cluster.metrics_url in its configuration." />
{:else if data}
  {#if look === 'alerts'}
    <ul class="w-list">
      {#each data.alerts as a (a.name + a.severity)}
        <li class="w-row"><span class="w-name">{words(a.name)}{a.count > 1 ? `, ${a.count} times` : ''}</span><em class:is-bad={a.severity === 'critical'}>{a.severity === 'critical' ? 'Critical' : 'Warning'}</em></li>
      {:else}
        <li><State text="No open alerts." /></li>
      {/each}
    </ul>
  {:else if look === 'summary'}
    <div class="cl-sum">
      <p class="w-big">{isOn.length}<small>of {data.nodes.length} {data.nodes.length === 1 ? 'server is' : 'servers are'} on</small></p>
      <div class="cl-meters">
        {@render meter('CPU', mean(isOn.map((n) => n.cpuPct)))}
        {@render meter('Memory', mean(isOn.map((n) => n.memoryPct)))}
        {#if used !== null}{@render meter('Storage', used)}{/if}
      </div>
    </div>
  {:else}
    <div class="cl">
      <ul>
        {#each data.nodes as n (n.name)}
          <li>
            <span class="cl-name"><strong class:is-off={!n.ready}>{n.name}</strong>{#if n.ready && n.temperature !== null}<span>{Math.round(n.temperature)} °C</span>{/if}</span>
            {#if n.ready}{@render meter('CPU', n.cpuPct)}{@render meter('Memory', n.memoryPct)}{:else}<span class="cl-off">Off</span>{/if}
          </li>
        {/each}
        {#if used !== null}
          <li><span class="cl-name"><strong>Storage</strong></span>{@render meter('Used', used)}<span class="cl-off">{size(data.storageUsedBytes ?? 0)} of {size(data.storageTotalBytes!)}</span></li>
        {/if}
      </ul>
      <p class="cl-alerts" title={data.alerts.map((a) => words(a.name)).join(', ')}>
        {#if data.alerts.length}<strong class:is-critical={isCritical}>{data.alerts.length} {data.alerts.length === 1 ? 'alert' : 'alerts'}</strong>{data.alerts.map((a) => words(a.name)).join(', ')}{:else}No open alerts.{/if}
      </p>
    </div>
  {/if}
{:else if answer.error}
  <State text="The metrics server does not answer." action="Try again" onclick={() => answer.retry()} />
{:else}
  <Loading rowHeight={44} />
{/if}

<style>
  .cl { display: flex; flex-direction: column; gap: var(--space-2); height: 100%; min-height: 0; }
  .cl ul { list-style: none; margin: 0; padding: 0; flex: 1; min-height: 0; overflow: auto; }
  .cl li { display: grid; grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr) minmax(0, 1fr); align-items: center; gap: var(--space-4); height: 48px; font-size: 13px; line-height: 18px; }
  .cl li + li { border-top: 1px solid var(--line); }
  .cl-name { display: flex; flex-direction: column; min-width: 0; color: var(--ink-muted); }
  .cl-name strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; font-weight: 500; color: var(--ink); }
  .cl-name strong.is-off, .cl-off { color: var(--ink-muted); }
  .cl-m { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--space-1) var(--space-2); font-size: 13px; line-height: 16px; color: var(--ink-muted); }
  .cl-v { font-variant-numeric: tabular-nums; color: var(--ink); }
  .cl-bar { grid-column: 1 / -1; height: 4px; border-radius: 2px; background: var(--data-track); overflow: hidden; }
  .cl-bar i { display: block; height: 100%; border-radius: inherit; background: var(--data-1); transition: width 300ms ease; }
  .cl-bar.is-high i { background: var(--danger); }
  .cl-alerts { flex: none; margin: 0; font-size: 13px; line-height: 18px; color: var(--ink-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .cl-alerts strong { margin-right: var(--space-2); font-weight: 500; color: var(--warning); }
  .cl-alerts strong.is-critical { color: var(--danger); }
  .cl-sum { display: flex; flex-direction: column; justify-content: space-between; gap: var(--space-2); height: 100%; }
  .cl-meters { display: grid; grid-template-columns: repeat(auto-fit, minmax(70px, 1fr)); gap: var(--space-3) var(--space-4); }
  @container w (max-width: 340px) { .cl li { gap: var(--space-3); } .cl-m { font-size: 12px; } }
</style>
