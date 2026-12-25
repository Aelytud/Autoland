<script lang="ts">
  import { flag, list, str } from './catalog.js';
  import { clock } from './live.svelte.js';
  import State from './State.svelte';

  interface Props {
    config: Record<string, unknown>;
    look: string;
    hour12: boolean;
    /** Made up places where none are chosen yet. */
    sample?: boolean;
    onsetup?: () => void;
  }
  let { config, look, hour12, sample = false, onsetup }: Props = $props();

  const zone = $derived(str(config, 'zone'));
  const hasSeconds = $derived(flag(config, 'seconds'));
  const hasDate = $derived(flag(config, 'date', true));
  const is12 = $derived(str(config, 'hours') ? str(config, 'hours') === '12' : hour12);
  const time = clock(() => (hasSeconds && look !== 'zones' ? 1000 : 60_000));

  function format(options: Intl.DateTimeFormatOptions, timeZone = zone): string {
    try {
      return new Intl.DateTimeFormat(undefined, { ...options, timeZone: timeZone || undefined }).format(time.now);
    } catch {
      return new Intl.DateTimeFormat(undefined, options).format(time.now);
    }
  }
  const hm = (timeZone = zone, second = false) => format({ hour: is12 ? 'numeric' : '2-digit', minute: '2-digit', second: second ? '2-digit' : undefined, hour12: is12 }, timeZone);
  const town = (z: string) => (z.split('/').pop() ?? '').replaceAll('_', ' ');
  const name = $derived(str(config, 'name') || (zone ? town(zone) : ''));
  const day = $derived(format({ weekday: 'long', day: 'numeric', month: 'long' }));
  /** "1:05 PM" is a time and a small sign behind it. */
  const digits = $derived(/^([\d:.]+)\s*(\D*)$/.exec(hm(zone, hasSeconds)) ?? [, hm(zone, hasSeconds), '']);

  const hands = $derived.by(() => {
    const [h = 0, m = 0, s = 0] = format({ hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' }).split(/\D+/).map(Number);
    return { h: ((h % 12) + m / 60) * 30, m: (m + (hasSeconds ? s / 60 : 0)) * 6, s: s * 6 };
  });

  const chosen = $derived(list<string>(config, 'zones').filter((z) => typeof z === 'string'));
  const places = $derived.by(() => {
    const here = wall(undefined);
    return (chosen.length || !sample ? chosen : ['America/New_York', 'Europe/London', 'Asia/Tokyo']).map((z) => {
      const there = wall(z);
      const minutes = Math.round((there - here) / 60_000);
      const days = Math.floor(there / 86_400_000) - Math.floor(here / 86_400_000);
      const ahead = `${minutes < 0 ? '−' : '+'}${Math.floor(Math.abs(minutes) / 60)}${minutes % 60 ? `:${String(Math.abs(minutes) % 60).padStart(2, '0')}` : ''} h`;
      return { z, name: town(z), time: hm(z), note: [minutes ? ahead : 'Same time', days > 0 ? 'tomorrow' : days < 0 ? 'yesterday' : ''].filter(Boolean).join(', ') };
    });
  });
  /** What a clock on the wall there shows, as if it were UTC. */
  function wall(timeZone: string | undefined): number {
    const parts = Object.fromEntries(new Intl.DateTimeFormat('en-US', { timeZone, year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', hourCycle: 'h23' }).formatToParts(time.now).map((p) => [p.type, Number(p.value)]));
    return Date.UTC(parts.year!, parts.month! - 1, parts.day, parts.hour, parts.minute);
  }
</script>

{#if look === 'zones'}
  {#if places.length}
    <ul class="ck-zones">
      {#each places as p (p.z)}
        <li><span class="ck-place"><strong>{p.name}</strong><span>{p.note}</span></span><time>{p.time}</time></li>
      {/each}
    </ul>
  {:else}
    <State text="No places yet." action="Choose places" onclick={onsetup} />
  {/if}
{:else}
  <div class="ck" class:is-hands={look === 'hands'} class:has-seconds={hasSeconds} class:is-12={is12}>
    {#if look === 'hands'}
      <svg viewBox="0 0 100 100" role="img" aria-label={hm()}>
        {#each { length: 60 }, i (i)}
          {#if i % 5 === 0}
            {#if !flag(config, 'numbers')}<line x1="50" y1="3" x2="50" y2={i % 15 ? 9 : 13} transform="rotate({i * 6} 50 50)" class="ck-mark" />{/if}
          {:else}
            <line x1="50" y1="3" x2="50" y2="5" transform="rotate({i * 6} 50 50)" class="ck-minute" />
          {/if}
        {/each}
        {#if flag(config, 'numbers')}
          {#each { length: 12 }, i (i)}
            <text x={50 + 41 * Math.sin(((i + 1) * Math.PI) / 6)} y={50 - 41 * Math.cos(((i + 1) * Math.PI) / 6)}>{i + 1}</text>
          {/each}
        {/if}
        <line x1="50" y1="55" x2="50" y2="26" transform="rotate({hands.h} 50 50)" class="ck-h" />
        <line x1="50" y1="57" x2="50" y2="12" transform="rotate({hands.m} 50 50)" class="ck-m" />
        {#if hasSeconds}<line x1="50" y1="60" x2="50" y2="9" transform="rotate({hands.s} 50 50)" class="ck-s" />{/if}
        <circle cx="50" cy="50" r="2.4" class:is-accent={hasSeconds} />
      </svg>
    {:else}
      <time class="ck-time">{digits[1]}{#if digits[2]}<small>{digits[2]}</small>{/if}</time>
    {/if}
    {#if name || hasDate}<span class="ck-day">{#if name}<strong>{name}</strong>{/if}{#if hasDate}<span>{day}</span>{/if}</span>{/if}
  </div>
{/if}

<style>
  .ck > * { --day: clamp(13px, min(9cqh, 6cqw), 26px); }
  .ck { container-type: size; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: var(--space-2); height: 100%; min-height: 0; }
  .ck-time { --size: min(33cqw, 100cqh - var(--day) * 1.3 - 10px); display: flex; align-items: baseline; gap: 0.12em; font-size: clamp(20px, var(--size), 280px); font-weight: 600; line-height: 1; letter-spacing: -0.03em; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .ck.has-seconds .ck-time { --size: min(22cqw, 100cqh - var(--day) * 1.3 - 10px); }
  .ck.is-12 .ck-time { --size: min(26cqw, 100cqh - var(--day) * 1.3 - 10px); }
  .ck.has-seconds.is-12 .ck-time { --size: min(18cqw, 100cqh - var(--day) * 1.3 - 10px); }
  .ck-time small { font-size: 0.4em; font-weight: 500; letter-spacing: 0; color: var(--ink-muted); }
  .ck-day { display: flex; justify-content: center; gap: var(--space-2); max-width: 100%; font-size: var(--day); line-height: 1.3; color: var(--ink-muted); white-space: nowrap; }
  .ck-day span, .ck-day strong { overflow: hidden; text-overflow: ellipsis; }
  .ck-day strong { font-weight: 500; color: var(--ink); }
  @container (max-height: 52px) {
    .ck-day { display: none; }
    .ck-time { font-size: min(33cqw, 100cqh); }
  }
  @container (max-width: 190px) { .ck-day strong + span { display: none; } }
  svg { flex: 1; min-height: 0; width: 100%; }
  line { stroke: var(--ink); stroke-linecap: round; }
  .ck-mark { stroke: var(--ink-muted); stroke-width: 1.6; }
  .ck-minute { stroke: var(--ink-subtle); stroke-width: 0.6; }
  .ck-h { stroke-width: 4; }
  .ck-m { stroke-width: 2.6; }
  .ck-s { stroke: var(--accent); stroke-width: 1.1; }
  circle { fill: var(--ink); }
  circle.is-accent { fill: var(--accent); }
  text { fill: var(--ink); font-size: 9px; font-weight: 500; text-anchor: middle; dominant-baseline: central; }
  ul { list-style: none; display: flex; flex-direction: column; height: 100%; margin: 0; padding: 0; overflow: auto; }
  li { flex: 1 0 44px; display: flex; align-items: center; justify-content: space-between; gap: var(--space-3); max-height: 64px; }
  li + li { border-top: 1px solid var(--line); }
  .ck-place { display: flex; flex-direction: column; min-width: 0; font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .ck-place > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ck-place strong { font-size: 14px; line-height: 20px; font-weight: 500; color: var(--ink); }
  li time { font-size: 20px; line-height: 28px; font-weight: 600; font-variant-numeric: tabular-nums; white-space: nowrap; }
</style>
