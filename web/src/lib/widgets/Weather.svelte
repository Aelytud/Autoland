<script lang="ts">
  import { Icon, type IconName } from '@aelytud/kronos-ui';
  import { portalApi } from '$lib/api/portal.js';
  import type { Place, Weather } from '$lib/types/portal.js';
  import { flag, str } from './catalog.js';
  import { live } from './live.svelte.js';
  import Loading from './Loading.svelte';
  import State from './State.svelte';

  interface Props {
    config: Record<string, unknown>;
    look: string;
    /** Shows made up weather, for a widget that has no place yet. */
    sample?: boolean;
    onsetup?: () => void;
  }
  let { config, look, sample = false, onsetup }: Props = $props();

  const place = $derived.by(() => {
    const p = config.place as Partial<Place> | null | undefined;
    return p && typeof p.lat === 'number' && typeof p.lon === 'number' ? (p as Place) : null;
  });
  const answer = live<Weather>(
    () => (place ? `${place.lat}:${place.lon}` : null),
    (key) => {
      const [lat, lon] = key.split(':').map(Number);
      return portalApi.getWeather(lat!, lon!);
    },
    15 * 60_000
  );

  const SAMPLE = {
    current: { time: '2026-06-12T14:00', temperature_2m: 21, apparent_temperature: 20, weather_code: 2, wind_speed_10m: 9, relative_humidity_2m: 48, is_day: 1 },
    hourly: { time: Array.from({ length: 13 }, (_, i) => `2026-06-12T${String(10 + i).padStart(2, '0')}:00`), temperature_2m: [17, 18, 20, 21, 21, 22, 22, 21, 20, 18, 17, 16, 15], precipitation_probability: [0, 0, 0, 5, 10, 20, 30, 45, 20, 10, 0, 0, 0], weather_code: [1, 1, 2, 2, 3, 3, 61, 61, 61, 3, 2, 1, 0] },
    daily: { time: ['12', '13', '14', '15', '16', '17', '18'].map((d) => `2026-06-${d}`), weather_code: [2, 1, 61, 80, 3, 0, 1], temperature_2m_max: [22, 24, 19, 18, 20, 25, 26], temperature_2m_min: [12, 13, 12, 10, 9, 12, 14], precipitation_probability_max: [30, 0, 80, 70, 20, 0, 5], sunrise: ['2026-06-12T05:31'], sunset: ['2026-06-12T21:24'] }
  } satisfies Weather;
  const data = $derived(answer.data ?? (sample && !place ? SAMPLE : null));

  function sky(code: number, isDay = true): { icon: IconName; text: string } {
    if (code <= 1) return { icon: isDay ? 'sun' : 'moon', text: 'Clear' };
    if (code === 2) return { icon: 'cloud', text: 'Partly cloudy' };
    if (code === 3) return { icon: 'cloud', text: 'Cloudy' };
    if (code <= 48) return { icon: 'cloud', text: 'Fog' };
    if (code <= 57) return { icon: 'droplet', text: 'Drizzle' };
    if (code <= 67) return { icon: 'droplet', text: 'Rain' };
    if (code <= 77) return { icon: 'snowflake', text: 'Snow' };
    if (code <= 82) return { icon: 'droplet', text: 'Showers' };
    if (code <= 86) return { icon: 'snowflake', text: 'Snow showers' };
    return { icon: 'zap', text: 'Thunderstorm' };
  }
  const isF = $derived(str(config, 'unit') === 'f');
  const deg = (c: number | null | undefined) => (c === null || c === undefined ? 'n/a' : `${Math.round(isF ? c * 1.8 + 32 : c)}°`.replace('-', '−'));
  const now = $derived(data ? sky(data.current.weather_code, data.current.is_day === 1) : null);
  const isNight = (time: string) => {
    const [rise, set] = [data?.daily.sunrise[0]?.slice(11, 16) ?? '06:00', data?.daily.sunset[0]?.slice(11, 16) ?? '20:00'];
    return time.slice(11, 16) < rise || time.slice(11, 16) >= set;
  };
  const hours = $derived(data ? data.hourly.time.map((time, i) => ({ time, code: data.hourly.weather_code[i] ?? 0, t: data.hourly.temperature_2m[i], rain: data.hourly.precipitation_probability[i] ?? 0 })).slice(1, 13): []);
  const days = $derived(data ? data.daily.time.map((d, i) => ({ d, name: i === 0 ? 'Today' : new Intl.DateTimeFormat(undefined, { weekday: 'short' }).format(new Date(`${d}T12:00`)), code: data.daily.weather_code[i] ?? 0, max: data.daily.temperature_2m_max[i], min: data.daily.temperature_2m_min[i], rain: data.daily.precipitation_probability_max[i] ?? 0 })) : []);
  const details = $derived(data && flag(config, 'details') ? [`Feels like ${deg(data.current.apparent_temperature)}`, `Wind ${Math.round(isF ? data.current.wind_speed_10m / 1.609 : data.current.wind_speed_10m)} ${isF ? 'mph' : 'km/h'}`, `Humidity ${Math.round(data.current.relative_humidity_2m)} %`, data.daily.sunset[0] ? `Sunset ${data.daily.sunset[0].slice(11, 16)}` : ''].filter(Boolean) : []);
</script>

{#if data && now}
  <div class="we is-{look}"><div class="we-in">
    <div class="we-now">
      <span class="we-icon"><Icon name={now.icon} size={30} /></span>
      <strong>{deg(data.current.temperature_2m)}</strong>
      <span class="we-text"><span>{now.text}</span><span>{place?.name ?? 'Your town'}</span></span>
      {#if days[0]}<span class="we-range" title="Highest and lowest today"><span>{deg(days[0].max)}</span><span>{deg(days[0].min)}</span></span>{/if}
    </div>
    {#if details.length}<p class="we-details">{#each details as d (d)}<span>{d}</span>{/each}</p>{/if}
    {#if look !== 'now' && look !== 'days'}
      <ol class="we-hours">
        {#each hours as h (h.time)}
          <li title={sky(h.code).text}><span>{h.time.slice(11, 13)}</span><Icon name={sky(h.code, !isNight(h.time)).icon} size={16} /><b>{deg(h.t)}</b></li>
        {/each}
      </ol>
    {/if}
    {#if look !== 'now' && look !== 'hours'}
      <!-- Low and wide: the week side by side. The stylesheet shows this one or the list. -->
      <ol class="we-week">
        {#each days as d (d.d)}
          <li title={sky(d.code).text}><span>{d.name}</span><Icon name={sky(d.code).icon} size={16} /><b>{deg(d.max)}</b><span>{deg(d.min)}</span></li>
        {/each}
      </ol>
      <ol class="we-days">
        {#each days.slice(1) as d (d.d)}
          <li title={sky(d.code).text}><span>{d.name}</span><Icon name={sky(d.code).icon} size={16} /><span class="we-rain">{d.rain >= 10 ? `${d.rain} %` : ''}</span><b>{deg(d.max)}</b><span>{deg(d.min)}</span></li>
        {/each}
      </ol>
    {/if}
  </div></div>
{:else if !place}
  <State text="Weather for the place you choose." action="Choose your town" onclick={onsetup} />
{:else if answer.error}
  <State text="The weather service does not answer." action="Try again" onclick={() => answer.retry()} />
{:else}
  <Loading shape="big" />
{/if}

<style>
  .we { container-type: size; height: 100%; min-height: 0; overflow: hidden; }
  .we-in { display: flex; flex-direction: column; justify-content: space-between; gap: var(--space-3); height: 100%; min-height: 0; }
  .we-now { flex: none; display: flex; align-items: center; gap: var(--space-3); min-width: 0; }
  .we-icon { flex: none; display: grid; }
  /* The icon has its size from a style of its own. */
  .we-icon :global(svg) { width: clamp(30px, min(18cqh, 12cqw), 72px) !important; height: auto !important; aspect-ratio: 1; }
  .we.is-now strong { font-size: clamp(34px, min(48cqh, 20cqw), 140px); }
  .we.is-now .we-icon :global(svg) { width: clamp(30px, min(42cqh, 17cqw), 110px) !important; }
  .we.is-now .we-text, .we.is-now .we-range { font-size: clamp(14px, min(11cqh, 4.6cqw), 26px); }
  .we.is-now .we-now { gap: clamp(var(--space-3), 4cqw, var(--space-8)); }
  .we-now strong { font-size: clamp(34px, min(20cqh, 14cqw), 84px); line-height: 1.18; font-weight: 600; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .we-text, .we-range { display: flex; flex-direction: column; min-width: 0; font-size: clamp(14px, min(7cqh, 3.4cqw), 20px); line-height: 1.43; }
  .we-text { flex: 1; }
  .we-text span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .we-range { text-align: right; font-variant-numeric: tabular-nums; }
  .we-text span + span, .we-range span + span { color: var(--ink-muted); }
  .we-details { display: flex; flex-wrap: wrap; gap: 0 var(--space-3); flex: none; margin: 0; font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  .we.is-now .we-in { justify-content: center; }
  ol { list-style: none; flex: none; margin: 0; padding: 0; font-size: 13px; line-height: 18px; font-variant-numeric: tabular-nums; color: var(--ink-muted); }
  b { font-weight: 500; color: var(--ink); }
  .we-hours { display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); }
  .we-hours li:nth-child(even) { display: none; }
  @container (min-width: 560px) { .we-hours { grid-template-columns: repeat(12, minmax(0, 1fr)); } .we-hours li:nth-child(even) { display: flex; } }
  .we-hours li { display: flex; flex-direction: column; align-items: center; gap: 2px; }
  /* A day that does not fit wraps out of sight as a whole. */
  .we-days { flex: 1; display: flex; flex-flow: column wrap; min-height: 0; overflow: hidden; }
  .we-days li { box-sizing: border-box; width: 100%; display: grid; grid-template-columns: minmax(0, 1fr) 20px 44px 32px 32px; align-items: center; gap: var(--space-2); flex: 1 0 30px; max-height: 44px; border-top: 1px solid var(--line); text-align: right; }
  .we-days li > span:first-child { text-align: left; color: var(--ink); }
  .we-week { display: none; flex: none; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); }
  .we-week li { display: flex; flex-direction: column; align-items: center; gap: 2px; min-width: 0; }
  .we-week li > span:first-child { max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--ink); }
  /* "As much as fits" adds the hours, then the days. */
  .we.is-auto .we-days { display: none; }
  @container (max-height: 104px) { .we-hours, .we-details { display: none; } }
  @container (max-height: 128px) { .we-details { display: none; } }
  @container (min-height: 236px) { .we.is-auto .we-days { display: flex; } }
  @container (min-height: 105px) and (max-height: 235px) { .we.is-auto .we-now strong { font-size: clamp(34px, min(28cqh, 14cqw), 84px); } }
  /* A list as wide as this has its numbers too far from the names. */
  @container (min-height: 236px) and (max-height: 440px) and (min-width: 560px) {
    .we.is-auto .we-days { display: none; }
    .we.is-auto .we-week { display: grid; }
    .we.is-auto .we-week li:first-child { display: none; }
  }
  /* Next days without the height for a list: the week in a row, and without the height for both only that. */
  @container (max-height: 209px) {
    .we.is-days .we-days { display: none; }
    .we.is-days .we-week { display: grid; }
    .we.is-days .we-now ~ .we-week li:first-child { display: none; }
  }
  @container (max-height: 139px) {
    .we.is-days .we-in { justify-content: center; }
    .we.is-days .we-now, .we.is-days .we-details { display: none; }
    .we.is-days .we-now ~ .we-week li:first-child { display: flex; }
  }
  @container (max-height: 79px) { .we-week :global(.u-icon) { display: none; } }
  /* Too small for more than now: that in the middle, and larger. */
  @container (max-height: 104px) and (max-width: 299px) { .we.is-auto .we-in { justify-content: center; } .we.is-auto strong { font-size: clamp(34px, min(48cqh, 22cqw), 60px); } }
  /* One row high and wide: now on the left, the week beside it. */
  @container (max-height: 104px) and (min-width: 300px) {
    .we.is-auto .we-in { flex-direction: row; align-items: center; justify-content: flex-start; gap: var(--space-5); }
    .we.is-auto .we-week { display: grid; flex: 1; }
    .we.is-auto .we-week li:first-child, .we.is-auto .we-range, .we.is-auto .we-text { display: none; }
  }
  @container (max-height: 104px) and (min-width: 300px) and (max-width: 359px) { .we.is-auto .we-week li:nth-child(n + 6) { display: none; } }
  @container (max-height: 104px) and (min-width: 520px) { .we.is-auto .we-text { display: flex; flex: 0 1 auto; } }
  @container (max-width: 230px) { .we-week li:nth-child(n + 5) { display: none; } }
  @container (max-width: 200px) {
    .we-text { display: none; }
    .we-range { margin-left: auto; }
    .we-days .we-rain { display: none; }
    .we-days li { grid-template-columns: minmax(0, 1fr) 20px 32px 32px; }
    .we-hours li:not(:nth-child(4n + 1)) { display: none; }
    .we-hours { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  }
</style>
