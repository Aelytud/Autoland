<script lang="ts">
  /** Calendar and countdown: everything about dates. */
  import { Calendar } from '@aelytud/kronos-ui';
  import { daysBetween, flag, isoDay, list, nextDay, str, type DayItem } from './catalog.js';
  import { clock } from './live.svelte.js';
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

  // --- Calendar
  const week = $derived(Array.from({ length: 7 }, (_, i) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - ((now.getDay() + 6) % 7) + i)));
  /** ISO week: the one with the Thursday. */
  const weekNumber = $derived.by(() => {
    const thursday = week[3]!;
    return Math.ceil((daysBetween(new Date(thursday.getFullYear(), 0, 1), thursday) + 1) / 7);
  });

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
  {#if look === 'week'}
    <div class="dy-week">
      <span class="dy-head"><strong>{text(now, { month: 'long', year: 'numeric' })}</strong><span>Week {weekNumber}</span></span>
      <ol>
        {#each week as d (d.getTime())}
          {@const isToday = isoDay(d) === isoDay(now)}
          <li class:is-today={isToday} class:is-weekend={d.getDay() % 6 === 0} aria-current={isToday ? 'date' : undefined}><span>{text(d, { weekday: 'short' }).slice(0, 2)}</span><b>{d.getDate()}</b></li>
        {/each}
      </ol>
    </div>
  {:else if look === 'day'}
    <div class="dy-day"><span class="dy-accent">{text(now, { weekday: 'long' })}</span><b>{now.getDate()}</b><span>{text(now, { month: 'long' })}, week {weekNumber}</span></div>
  {:else}
    <div class="dy-month"><Calendar value={null} today={now} /></div>
  {/if}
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
  .dy-month { display: flex; align-items: center; height: 100%; }
  /* The days here are for reading; picking one would do nothing. */
  .dy-month :global(.u-cal) { width: 100%; }
  .dy-month :global(.u-cal-grid) { grid-template-columns: repeat(7, minmax(0, 1fr)); justify-items: center; }
  .dy-month :global(.u-cal-day) { pointer-events: none; }
  .dy-month :global(.u-cal-day.is-today) { width: 30px; height: 30px; border-radius: 50%; background: var(--ink); color: var(--bg-000); }
  .dy-month :global(.u-cal-day.is-today::after) { display: none; }
  .dy-week { container-type: size; display: flex; flex-direction: column; justify-content: space-between; gap: var(--space-2); height: 100%; }
  .dy-head { display: flex; justify-content: space-between; gap: var(--space-2); font-size: 13px; line-height: 18px; color: var(--ink-muted); white-space: nowrap; }
  .dy-head strong { font-weight: 600; color: var(--ink); }
  ol { list-style: none; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); margin: 0; padding: 0; }
  ol li { display: flex; flex-direction: column; align-items: center; gap: 2px; font-size: 12px; line-height: 16px; color: var(--ink-muted); }
  ol b { display: grid; place-items: center; width: 30px; height: 30px; border-radius: 50%; font-size: 15px; font-weight: 500; color: var(--ink); }
  .is-weekend b { color: var(--ink-muted); }
  .is-today { color: var(--ink); }
  .is-today b { background: var(--ink); color: var(--bg-000); font-weight: 600; }
  @container (max-width: 220px) { ol b { width: 24px; height: 24px; font-size: 13px; } }
  .dy-day { container-type: size; display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100%; font-size: 13px; line-height: 18px; color: var(--ink-muted); white-space: nowrap; }
  .dy-day b { font-size: min(100cqh - 38px, 60cqw); line-height: 1.06; letter-spacing: -0.03em; color: var(--ink); }
  .dy-accent { font-weight: 500; color: var(--accent); }
  .dy-count { display: flex; flex-direction: column; justify-content: space-between; gap: var(--space-1); height: 100%; }
  .dy-exact { display: flex; flex-wrap: wrap; gap: 0 var(--space-4); height: 40px; overflow: hidden; }
  .dy-exact span { display: flex; align-items: baseline; gap: var(--space-1); font-size: 13px; line-height: 40px; color: var(--ink-muted); }
  .dy-exact b { font-size: 30px; letter-spacing: -0.02em; color: var(--ink); }
  .dy-under { display: flex; flex-direction: column; margin: 0; font-size: 14px; line-height: 20px; }
  .dy-under > *, .dy-name > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dy-under strong { font-weight: 500; }
  .dy-under span { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .dy-name { display: flex; flex-direction: column; min-width: 0; }
  .dy-name span + span { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .w-row strong { flex: none; font-size: 14px; font-weight: 500; font-variant-numeric: tabular-nums; }
  .is-past { color: var(--ink-muted); }
</style>
