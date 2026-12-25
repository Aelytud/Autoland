<script lang="ts">
  /** What shapes the page: a greeting, headings and drawings made of characters. */
  import { AsciiLayer, type AsciiStyleId } from '@aelytud/kronos-ui';
  import { ARTS } from '$lib/constellation.js';
  import { greet } from '$lib/greeting.js';
  import { flag, num, str } from './catalog.js';
  import { clock } from './live.svelte.js';

  interface Props {
    kind: 'greeting' | 'heading' | 'drawing';
    config: Record<string, unknown>;
    look: string;
    person: string;
    hour12: boolean;
    /** Pictures in the list of widgets do not move. */
    isStill?: boolean;
  }
  let { kind, config, look, person, hour12, isStill = false }: Props = $props();

  const time = clock(() => 60_000);
  const line = $derived(
    [
      flag(config, 'date', true) ? new Intl.DateTimeFormat(undefined, { weekday: 'long', day: 'numeric', month: 'long' }).format(time.now) : '',
      flag(config, 'clock') ? new Intl.DateTimeFormat(undefined, { hour: hour12 ? 'numeric' : '2-digit', minute: '2-digit', hour12 }).format(time.now) : ''
    ].filter(Boolean).join(', ')
  );
  const art = $derived((ARTS.find((a) => a.id === config.art)?.id ?? 'contours') as AsciiStyleId);
  const cell = $derived(Math.min(28, Math.max(8, num(config, 'cell', 12))));
  const ink = $derived(/^#[0-9a-f]{6}$/i.test(str(config, 'ink')) ? str(config, 'ink') : undefined);
</script>

{#if kind === 'greeting'}
  <div class="dc is-{look}">
    <p class="dc-hello">{greet(time.now, person, str(config, 'text'))}</p>
    {#if line}<p class="dc-line">{line}</p>{/if}
  </div>
{:else if kind === 'heading'}
  <div class="dc-head is-{look}">
    <h2>{str(config, 'text') || 'Heading'}</h2>
  </div>
{:else}
  <div class="dc-art">
    {#key `${art} ${cell}`}<AsciiLayer variant={art} {cell} {ink} strength={num(config, 'strength', 60) / 100} speed={isStill ? 0 : num(config, 'speed', 100) / 100} interactive={flag(config, 'follows', true)} />{/key}
  </div>
{/if}

<style>
  .dc { container-type: size; display: flex; flex-direction: column; justify-content: center; gap: var(--space-1); height: 100%; min-height: 0; overflow: hidden; }
  .dc.is-center { align-items: center; text-align: center; }
  p, h2 { margin: 0; max-width: 100%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dc-hello { flex: none; font-size: clamp(20px, min(7cqw, 38cqh), 88px); line-height: 1.25; font-weight: 600; letter-spacing: -0.02em; }
  .dc-line { flex: none; font-size: clamp(14px, min(3cqw, 15cqh), 20px); line-height: 1.4; color: var(--ink-muted); }
  @container (max-height: 64px) { .dc-line { display: none; } }
  .dc-head { display: flex; align-items: flex-end; height: 100%; min-height: 0; }
  h2 { font-size: clamp(22px, min(60cqh, 9cqw), 72px); line-height: 1.3; font-weight: 600; letter-spacing: -0.01em; }
  .is-small h2, .is-line h2 { font-size: 16px; line-height: 24px; letter-spacing: 0; }
  .is-line { padding-bottom: var(--space-2); border-bottom: 1px solid var(--line-strong); }
  .dc-art { position: relative; height: 100%; }
</style>
