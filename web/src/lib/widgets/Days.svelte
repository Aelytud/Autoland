<script lang="ts">
  /** Calendar and countdown: everything about dates. */
  import { daysBetween, flag, isoDay, list, nextDay, str, type DayItem } from './catalog.js';
  import { clock } from './live.svelte.js';
  import CalendarView from './CalendarView.svelte';
  import State from './State.svelte';

  interface Props {
    kind: 'calendar' | 'countdown';
    config: Record<string, unknown>;
    look: string;
    sample?: boolean;
    onsetup?: () => void;
  }
  let { kind, config, look, sample = false, onsetup }: Props = $props();

  const time = clock(() => 60_000);
  const now = $derived(time.now);
  const text = (d: Date, options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(undefined, options).format(d);

  // --- Countdown
  const SAMPLE: DayItem[] = $derived([
    { name: 'New Year', date: isoDay(new Date(now.getFullYear() + 1, 0, 1)) },
    { name: 'Summer holidays', date: isoDay(new Date(now.getFullYear() + 1, 6, 5)) },
    { name: 'Birthday', date: isoDay(new Date(now.getFullYear() + 1, 2, 14)) }
  ]);
  const single = $derived.by((): { item: DayItem; day: Date } | null => {
    const own = { name: str(config, 'name'), date: str(config, 'date'), yearly: flag(config, 'yearly') };
    const item = nextDay(own, now) ? own : sample ? SAMPLE[0]! : null;
    const day = item && nextDay(item, now);
    return item && day ? { item, day } : null;
  });
  const several = $derived.by(() => {
    const own = list<DayItem>(config, 'days');
    return (own.length || !sample ? own : SAMPLE)
      .map((item) => ({ item, day: nextDay(item, now) }))
      .filter((d): d is { item: DayItem; day: Date } => d.day !== null)
      .map((d) => ({ ...d, days: daysBetween(now, d.day) }))
      .sort((a, b) => Number(a.days < 0) - Number(b.days < 0) || Math.abs(a.days) - Math.abs(b.days));
  });
  const days = $derived(single ? daysBetween(now, single.day) : 0);
  const exact = $derived.by(() => {
    const minutes = single ? Math.max(0, Math.ceil((single.day.getTime() - now.getTime()) / 60_000)) : 0;
    return [
      { n: Math.floor(minutes / 1440), unit: 'days' },
      { n: Math.floor((minutes % 1440) / 60), unit: 'hours' },
      { n: minutes % 60, unit: 'minutes' }
    ].map((p) => ({ ...p, unit: p.n === 1 ? p.unit.slice(0, -1) : p.unit }));
  });
  const inDays = (n: number) => (n === 0 ? 'Today' : n === 1 ? 'Tomorrow' : n === -1 ? 'Yesterday' : n < 0 ? `${-n} days ago` : `${n} days`);
</script>

{#if kind === 'calendar'}
  <CalendarView {now} {look} />
{:else if look === 'list'}
  {#if several.length}
    <ul class="w-list">
      {#each several as d, i (i)}
        <li class="w-row" class:is-past={d.days < 0}><span class="dy-name"><span>{d.item.name || 'Unnamed day'}</span><span>{text(d.day, { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric' })}</span></span><strong>{inDays(d.days)}</strong></li>
      {/each}
    </ul>
  {:else}
    <State text="No days yet." action="Add days" onclick={onsetup} />
  {/if}
{:else if !single}
  <State text="Nothing to look forward to yet." action="Choose a day" onclick={onsetup} />
{:else}
  <div class="dy-count">
    {#if look === 'exact' && days > 0}
      <div class="dy-exact">{#each exact as p (p.unit)}<span><b>{p.n}</b>{p.unit}</span>{/each}</div>
    {:else}
      <p class="w-big">{days === 0 ? 'Today' : Math.abs(days)}{#if days !== 0}<small>{Math.abs(days) === 1 ? 'day' : 'days'}{days < 0 ? ' ago' : ''}</small>{/if}</p>
    {/if}
    <p class="dy-under"><strong>{single.item.name || 'Unnamed day'}</strong><span>{text(single.day, { weekday: 'short', day: 'numeric', month: 'long', year: 'numeric' })}</span></p>
  </div>
{/if}

<style>
  b { font-weight: 600; font-variant-numeric: tabular-nums; }
  .dy-count { display: flex; flex-direction: column; justify-content: space-between; gap: var(--space-1); height: 100%; }
  .dy-count .w-big { font-size: clamp(28px, min(50cqh, 22cqw), 180px); }
  .dy-exact { display: flex; flex-wrap: wrap; gap: 0 var(--space-4); overflow: hidden; }
  .dy-exact span { display: flex; align-items: baseline; gap: var(--space-1); font-size: clamp(13px, min(12cqh, 4cqw), 22px); line-height: 1.4; color: var(--ink-muted); }
  .dy-exact b { font-size: clamp(26px, min(34cqh, 11cqw), 84px); line-height: 1.18; letter-spacing: -0.02em; color: var(--ink); }
  .dy-under { display: flex; flex-direction: column; margin: 0; font-size: clamp(14px, min(12cqh, 6cqw), 22px); line-height: 1.4; }
  .dy-under > *, .dy-name > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dy-under strong { font-weight: 500; }
  .dy-under span { font-size: clamp(13px, 0.8em, 17px); line-height: 1.4; color: var(--ink-muted); }
  .dy-name { display: flex; flex-direction: column; min-width: 0; }
  .dy-name span + span { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .w-row strong { flex: none; font-size: 14px; font-weight: 500; font-variant-numeric: tabular-nums; }
  .is-past { color: var(--ink-muted); }
</style>
