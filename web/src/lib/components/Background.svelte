<script lang="ts" module>
  import { getKronosTheme } from '@aelytud/kronos-ui';
  import { brightness, brightnessOf, pageVeil, veilFor, type Veil } from '$lib/contrast.js';
  import type { Background } from '$lib/home.js';

  export const hasBackground = (b: Background): boolean => b.source !== 'none' && (b.source !== 'custom' || b.picture !== null);

  /** Darker and lighter parts of each picture that was loaded; one that cannot be read may be anything. */
  const measured = $state<Record<string, [number, number]>>({});
  function rangeOf(b: Background): [number, number] {
    if (b.source !== 'color') return measured[sourceOf(b)] ?? [0.1, 0.62];
    const all = [b.colors[0], b.colors[1] ?? b.colors[0]].map(brightness);
    return [Math.min(...all), Math.max(...all)];
  }

  /** What keeps the text in the header readable. Character art keeps the colours of the theme. */
  export function headerVeil(b: Background): Veil | null {
    if (!hasBackground(b) || b.source === 'art') return null;
    const [dark, light] = rangeOf(b);
    const wish = (b.dim / 100) * 0.9;
    return b.source === 'color' ? veilFor(dark, light, wish) : veilFor(dark, light, wish, true);
  }

  const sourceOf = (b: Background): string => (b.source === 'photo' ? `/images/${photoOf(b)}.jpg` : (pictureUrl(b.picture) ?? ''));
</script>

<script lang="ts">
  import { AsciiLayer } from '@aelytud/kronos-ui';
  import { artOf, photoOf } from '$lib/constellation.js';
  import { pictureUrl } from '$lib/state/home.svelte.js';

  /** What lies behind the greeting or behind the whole page. */
  interface Props {
    background: Background;
    isPage?: boolean;
    /** Where the text stands that the art leaves free. */
    align?: 'center' | 'start';
  }
  let { background: b, isPage = false, align = 'center' }: Props = $props();

  const src = $derived(sourceOf(b));
  const isPhoto = $derived(b.source === 'photo');
  const art = $derived(artOf(b));
  const veil = $derived.by(() => {
    // Behind the page the veil has the colour of the theme, dense enough for text without a card.
    if (isPage) return `color-mix(in srgb, var(--bg-000) ${pageVeil(getKronosTheme() === 'light', ...rangeOf(b), b.dim / 100) * 100}%, transparent)`;
    const v = headerVeil(b);
    return v ? `rgb(${v.isDark ? '0 0 0' : '255 255 255'} / ${v.alpha})` : 'none';
  });

  let failed = $state<string | null>(null);
  function measure(e: Event): void {
    failed = null;
    try {
      const canvas = document.createElement('canvas');
      canvas.width = 24;
      canvas.height = 12;
      const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
      ctx.drawImage(e.currentTarget as HTMLImageElement, 0, 0, 24, 12);
      measured[src] = brightnessOf(ctx.getImageData(0, 0, 24, 12).data);
    } catch {
      measured[src] = [0, 1];
    }
  }
</script>

<div class="bg">
  {#if b.source === 'art'}
    <div class="bg-in" class:is-clear={!isPage} class:is-start={align === 'start'}>
      {#key `${art} ${b.cell}`}
        <AsciiLayer variant={art} cell={b.cell} strength={(b.strength / 100) * (isPage ? 0.4 : 0.8)} speed={b.speed / 100} ink={b.ink ?? undefined} interactive={b.follows} drift={isPage} />
      {/key}
    </div>
  {:else}
    <!-- Blurred edges fade out, so the picture reaches a little further than the frame. -->
    <div class="bg-in" style:filter={b.blur ? `blur(${b.blur}px)` : undefined} style:inset="{-2 * b.blur}px">
      {#if b.source === 'color'}
        <div class="bg-color" style:background={b.colors[1] ? `linear-gradient(120deg, ${b.colors[0]}, ${b.colors[1]})` : b.colors[0]}></div>
      {:else if src && failed !== src}
        <img {src} srcset={isPhoto ? `${src.replace('.jpg', '-sm.jpg')} 640w, ${src} 1600w` : undefined} sizes={isPhoto ? '100vw' : undefined} alt="" decoding="async" referrerpolicy="no-referrer" style:object-position="50% {b.position === 'top' ? 0 : b.position === 'bottom' ? 100 : 50}%" onload={measure} onerror={() => (failed = src)} />
      {/if}
    </div>
    <div class="bg-veil" style:background={veil}></div>
  {/if}
</div>

<style>
  .bg, .bg-in, .bg-veil { position: absolute; inset: 0; }
  .bg { overflow: hidden; background: var(--bg-200); }
  .bg:has(.is-clear), .bg:has(:global(.u-ascii-layer)) { background: none; }
  .bg-color { height: 100%; }
  img { display: block; width: 100%; height: 100%; object-fit: cover; }
  /* The art thins out where the greeting stands. */
  .is-clear { mask-image: radial-gradient(ellipse 46% 62% at 50% 50%, rgb(0 0 0 / 0.12) 55%, black 100%); }
  .is-clear.is-start { mask-image: linear-gradient(90deg, rgb(0 0 0 / 0.12) 38%, black 72%); }
</style>
