<script lang="ts">
  import { Icon } from '@aelytud/kronos-ui';
  import type { Snippet } from 'svelte';
  import type { Background as Ground, Header } from '$lib/home.js';
  import { clock } from '$lib/widgets/live.svelte.js';
  import Background, { hasBackground, headerVeil } from './Background.svelte';

  /** The top of the page: who is here, what time it is, and the search. */
  interface Props {
    header: Header;
    background: Ground;
    /** What to call the person; empty when nobody is known. */
    person: string;
    /** Name of the page and the line under it, for pages without a greeting. */
    title: string;
    subtitle: string;
    greets: boolean;
    hour12: boolean;
    status: { tone: string; text: string } | null;
    search?: Snippet;
    tools: Snippet;
  }
  let { header: h, background, person, title, subtitle, greets, hour12, status, search, tools }: Props = $props();

  const time = clock(() => 60_000);
  const part = $derived.by(() => {
    const hour = time.now.getHours();
    return hour < 5 ? 'Good night' : hour < 12 ? 'Good morning' : hour < 18 ? 'Good afternoon' : 'Good evening';
  });
  const isGreeting = $derived(h.greets && greets);
  const headline = $derived.by(() => {
    if (!isGreeting) return title;
    if (h.text.trim()) return h.text.replaceAll('{greeting}', part).replaceAll('{name}', person).trim();
    return person ? `${part}, ${person}` : part;
  });
  const day = $derived(new Intl.DateTimeFormat(undefined, { weekday: 'long', day: 'numeric', month: 'long' }).format(time.now));
  const hm = $derived(new Intl.DateTimeFormat(undefined, { hour: hour12 ? 'numeric' : '2-digit', minute: '2-digit', hour12 }).format(time.now));
  const line = $derived([h.date ? day : '', h.clock === 'line' ? hm : ''].filter(Boolean).join(', '));

  const hasPicture = $derived(background.scope === 'header' && hasBackground(background));
  const veil = $derived(hasPicture ? headerVeil(background) : null);
</script>

<header class="gr is-{h.size} is-{h.align}" class:has-picture={hasPicture} class:on-dark={veil?.isDark} class:on-light={veil && !veil.isDark}>
  {#if hasPicture}<div class="gr-ground" aria-hidden="true"><Background {background} align={h.align} /></div>{/if}
  <div class="gr-tools">{@render tools()}</div>
  <div class="gr-text">
    {#if h.clock === 'large'}<time class="gr-clock">{hm}</time>{/if}
    {#if line}<p class="gr-line">{line}</p>{/if}
    <h1>{headline}</h1>
    {#if !isGreeting && subtitle}<p class="gr-line">{subtitle}</p>{/if}
  </div>
  {#if search}<div class="gr-search">{@render search()}</div>{/if}
  {#if h.status && status}<p class="gr-status is-{status.tone}">{status.text}</p>{/if}
</header>

<style>
  .gr { --gr-quiet: var(--ink-muted); position: relative; display: flex; flex-direction: column; align-items: center; gap: var(--space-6); padding: calc(var(--space-6) + var(--space-8)) var(--space-6) var(--space-6); border-radius: var(--radius-lg); text-align: center; isolation: isolate; }
  .gr.is-start { align-items: flex-start; text-align: left; }
  .gr.has-picture { padding-block: calc(var(--space-12) + var(--space-6)) calc(var(--space-6) + var(--space-8)); overflow: hidden; box-shadow: inset 0 0 0 1px var(--line); }
  .gr.is-start:not(.has-picture) { padding-inline: 0; }
  .gr-ground { position: absolute; inset: 0; z-index: -1; }
  .on-dark { --gr-quiet: rgb(255 255 255 / 0.86); color: white; }
  .on-light { --gr-quiet: rgb(0 0 0 / 0.8); color: black; }

  .gr-text { display: flex; flex-direction: column; gap: var(--space-1); min-width: 0; max-width: 100%; }
  h1 { margin: 0; font-size: 32px; line-height: 40px; font-weight: 600; letter-spacing: -0.02em; overflow-wrap: anywhere; text-wrap: balance; }
  .gr-line, .gr-status { margin: 0; font-size: 14px; line-height: 20px; color: var(--gr-quiet); }
  .gr-status { margin-top: calc(-1 * var(--space-3)); }
  .gr-status:is(.is-danger, .is-warning) { font-weight: 500; color: inherit; }
  .gr-clock { font-size: clamp(56px, 12vw, 96px); line-height: 1; font-weight: 600; letter-spacing: -0.04em; font-variant-numeric: tabular-nums; }
  .gr-search { width: min(620px, 100%); }
  .gr-tools { position: absolute; top: var(--space-3); right: var(--space-3); display: flex; gap: var(--space-2); }
  .gr:not(.has-picture) .gr-tools { right: 0; }

  .gr.is-medium { gap: var(--space-4); padding-block: calc(var(--space-5) * 2) var(--space-3); }
  .gr.is-medium.has-picture { padding-block: var(--space-12) var(--space-8); }
  .is-medium h1 { font-size: 26px; line-height: 32px; }
  .is-medium .gr-clock { font-size: 56px; }

  /* One line where there is room for it. */
  .gr.is-small { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 420px) auto; align-items: center; gap: var(--space-2) var(--space-6); padding-block: var(--space-3); text-align: left; }
  .gr.is-small:not(.has-picture) { padding: 0; }
  .is-small h1 { font-size: 20px; line-height: 26px; }
  .is-small .gr-text { gap: 0; }
  .is-small .gr-clock { font-size: 32px; }
  .is-small .gr-tools { position: static; grid-column: 3; grid-row: 1; }
  .is-small .gr-text { grid-column: 1; grid-row: 1; }
  .is-small .gr-search { grid-column: 2; grid-row: 1; width: 100%; }
  .is-small .gr-status { grid-column: 1 / -1; margin: 0; }
  @media (max-width: 860px) {
    .gr.is-small { grid-template-columns: minmax(0, 1fr) auto; }
    .is-small .gr-tools { grid-column: 2; }
    .is-small .gr-search { grid-column: 1 / -1; grid-row: 2; }
  }
  @media (max-width: 560px) {
    .is-small .gr-tools :global(button span) { display: none; }
    .gr { padding-inline: var(--space-4); }
    h1 { font-size: 28px; line-height: 34px; }
    .gr:not(.is-small, .has-picture) { padding-inline: 0; }
  }
</style>
