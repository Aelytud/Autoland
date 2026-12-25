<script lang="ts">
  /**
   * The calendar fits itself to its frame: only today in a small one, this week in a low one, more
   * weeks the higher it gets, whole months once they fit, and several months side by side when it is
   * wide. Everything grows with the room there is.
   */
  import { isoDay, weekOf } from './catalog.js';

  interface Props {
    now: Date;
    look: string;
  }
  let { now, look }: Props = $props();

  let width = $state(0);
  let height = $state(0);

  const HEAD = 24;
  const NAMES = 20;
  /** Lowest line of days that still reads well. */
  const LINE = 24;
  const MONTH_WIDTH = 210;
  /** As --space-8. */
  const GAP = 32;

  const text = (d: Date, options: Intl.DateTimeFormatOptions) => new Intl.DateTimeFormat(undefined, options).format(d);
  const add = (d: Date, days: number) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + days);
  const monday = (d: Date) => add(d, -((d.getDay() + 6) % 7));
  const weekFrom = (start: Date) => Array.from({ length: 7 }, (_, i) => add(start, i));

  const lines = $derived(Math.max(1, Math.floor((height - HEAD - NAMES) / LINE)));
  const isDay = $derived(look === 'day' || (width > 0 && (width < 168 || height < HEAD + NAMES + LINE)));

  function month(offset: number): { key: string; start: Date; weeks: Date[][] } {
    const start = new Date(now.getFullYear(), now.getMonth() + offset, 1);
    const weeks: Date[][] = [];
    for (let d = monday(start); weeks.length === 0 || (d.getMonth() === start.getMonth() && d >= start); d = add(d, 7)) weeks.push(weekFrom(d));
    return { key: isoDay(start), start, weeks };
  }
  const hasMonth = $derived(lines >= month(0).weeks.length);
  const months = $derived(hasMonth ? Array.from({ length: Math.min(4, Math.max(1, Math.floor((width + GAP) / (MONTH_WIDTH + GAP)))) }, (_, i) => month(i)) : []);
  /** Low frames start with this week. */
  const weeks = $derived(Array.from({ length: Math.min(4, lines) }, (_, i) => weekFrom(add(monday(now), i * 7))));
  /** Room for one line of days, which sets how large they are. */
  const line = $derived((height - HEAD - NAMES) / Math.max(1, hasMonth ? Math.max(...months.map((m) => m.weeks.length)) : weeks.length));
  const column = $derived((width - (Math.max(1, months.length) - 1) * GAP) / Math.max(1, months.length) / 7);
  const dot = $derived(Math.max(20, Math.min(line - 2, column - 2, 52)));
</script>

{#snippet grid(rows: Date[][], inMonth: number | null)}
  <div class="cv-grid" role="presentation">
    <div class="cv-names" aria-hidden="true">{#each rows[0]! as d (d.getTime())}<span>{text(d, { weekday: 'short' }).slice(0, 2)}</span>{/each}</div>
    {#each rows as row (row[0]!.getTime())}
      <div class="cv-row">
        {#each row as d (d.getTime())}
          {@const isToday = isoDay(d) === isoDay(now)}
          <span class={['cv-d', { 'is-today': isToday && (inMonth === null || d.getMonth() === inMonth), 'is-weekend': d.getDay() % 6 === 0, 'is-out': inMonth !== null && d.getMonth() !== inMonth, 'is-past': inMonth === null && isoDay(d) < isoDay(now) }]} aria-current={isToday ? 'date' : undefined}><b>{d.getDate()}</b></span>
        {/each}
      </div>
    {/each}
  </div>
{/snippet}

<div class="cv" bind:clientWidth={width} bind:clientHeight={height} style:--dot="{dot}px">
  {#if width === 0}
    <!-- Measured first, so nothing jumps. -->
  {:else if isDay}
    <div class="cv-day"><span class="cv-accent">{text(now, { weekday: width < 100 ? 'short' : 'long' })}</span><b>{now.getDate()}</b><span class="cv-under">{text(now, { month: width < 100 ? 'short' : 'long' })}{width >= 150 ? `, week ${weekOf(now)}` : ''}</span></div>
  {:else if hasMonth}
    <div class="cv-months">
      {#each months as m (m.key)}
        <section>
          <div class="cv-head"><strong>{text(m.start, { month: 'long', year: 'numeric' })}</strong>{#if m === months[0]}<span>Week {weekOf(now)}</span>{/if}</div>
          {@render grid(m.weeks, m.start.getMonth())}
        </section>
      {/each}
    </div>
  {:else}
    <section>
      <div class="cv-head"><strong>{text(now, { month: 'long', year: 'numeric' })}</strong><span>Week {weekOf(now)}</span></div>
      {@render grid(weeks, null)}
    </section>
  {/if}
</div>

<style>
  .cv { container-type: size; height: 100%; min-height: 0; overflow: hidden; }
  .cv-months { display: flex; gap: var(--space-8); height: 100%; }
  section { flex: 1; display: flex; flex-direction: column; min-width: 0; height: 100%; }
  .cv-head { flex: none; display: flex; justify-content: space-between; gap: var(--space-2); height: 24px; font-size: 13px; line-height: 18px; color: var(--ink-muted); white-space: nowrap; }
  .cv-head strong { overflow: hidden; text-overflow: ellipsis; font-weight: 600; color: var(--ink); }
  .cv-grid { flex: 1; display: flex; flex-direction: column; min-height: 0; }
  .cv-names, .cv-row { display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); justify-items: center; align-items: center; }
  .cv-names { flex: none; height: 20px; font-size: 12px; line-height: 16px; color: var(--ink-muted); }
  .cv-row { flex: 1; min-height: 0; max-height: 60px; }
  .cv-d { display: grid; place-items: center; width: var(--dot); height: var(--dot); border-radius: 50%; color: var(--ink); }
  .cv-d b { font-size: clamp(12px, calc(var(--dot) * 0.46), 22px); line-height: 1; font-weight: 500; font-variant-numeric: tabular-nums; }
  .is-weekend, .is-past { color: var(--ink-muted); }
  .is-out { color: var(--ink-subtle); }
  .is-out b { font-weight: 400; }
  .cv-d.is-today { background: var(--ink); color: var(--bg-000); }
  .cv-d.is-today b { font-weight: 600; }
  .cv-day { display: flex; flex-direction: column; align-items: center; justify-content: center; height: 100%; font-size: 13px; line-height: 18px; color: var(--ink-muted); white-space: nowrap; }
  .cv-day b { font-size: clamp(20px, min(100cqh - 38px, 60cqw), 200px); line-height: 1.06; font-weight: 600; letter-spacing: -0.03em; font-variant-numeric: tabular-nums; color: var(--ink); }
  .cv-accent { font-weight: 500; color: var(--accent); }
  /* One line high: beside each other. */
  @container (max-height: 72px) { .cv-day { flex-direction: row; gap: var(--space-2); font-size: 14px; } .cv-day b { order: -1; font-size: clamp(20px, min(100cqh - 4px, 40cqw), 44px); } }
  @container (max-height: 72px) and (max-width: 69px) { .cv-accent { display: none; } }
  @container (max-height: 72px) and (max-width: 149px) { .cv-under { display: none; } }
</style>
