<script lang="ts">
  /*
   * The banner picture behind the greeting: a few calm landscapes drawn here, or the
   * person's own photo. Layers of hills under a sky; nothing that competes with the text.
   */
  import type { Wallpaper } from '$lib/prefs.svelte.js';

  interface Props {
    kind: Wallpaper;
    image?: string | null;
  }
  let { kind, image = null }: Props = $props();

  const hsl = (h: number, s: number, l: number) => `hsl(${h} ${s}% ${l}%)`;
  type Scene = { sky: [string, string]; sun: string; layers: string[] };
  const SCENES: Record<Exclude<Wallpaper, 'none' | 'custom'>, Scene> = {
    meadow: { sky: [hsl(200, 70, 72), hsl(40, 80, 88)], sun: hsl(45, 100, 92), layers: [hsl(150, 25, 62), hsl(120, 30, 48), hsl(100, 35, 36)] },
    lake: { sky: [hsl(210, 60, 58), hsl(195, 50, 85)], sun: hsl(50, 100, 95), layers: [hsl(215, 25, 55), hsl(210, 35, 40), hsl(200, 45, 30)] },
    dusk: { sky: [hsl(260, 40, 30), hsl(20, 80, 70)], sun: hsl(35, 100, 80), layers: [hsl(280, 20, 35), hsl(270, 25, 24), hsl(260, 30, 15)] },
    forest: { sky: [hsl(170, 30, 70), hsl(60, 40, 88)], sun: hsl(55, 90, 92), layers: [hsl(160, 20, 50), hsl(150, 30, 34), hsl(140, 35, 22)] }
  };
  const PATHS = [
    'M0 150 C 120 110 220 140 320 120 S 520 90 640 130 S 860 100 1000 125 L1000 300 L0 300 Z',
    'M0 190 C 140 160 260 200 400 170 S 640 150 760 185 S 900 170 1000 180 L1000 300 L0 300 Z',
    'M0 240 C 160 215 300 250 470 225 S 760 210 1000 235 L1000 300 L0 300 Z'
  ];
</script>

{#if kind === 'custom' && image}
  <img class="wp" src={image} alt="" />
{:else if kind !== 'none' && kind !== 'custom'}
  {@const s = SCENES[kind]}
  <svg class="wp" viewBox="0 0 1000 300" preserveAspectRatio="xMidYMax slice" aria-hidden="true">
    <defs>
      <linearGradient id="wp-sky-{kind}" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0" stop-color={s.sky[0]} />
        <stop offset="1" stop-color={s.sky[1]} />
      </linearGradient>
    </defs>
    <rect width="1000" height="300" fill="url(#wp-sky-{kind})" />
    <circle cx="680" cy="110" r="34" fill={s.sun} opacity="0.9" />
    {#each s.layers as fill, i (i)}<path d={PATHS[i]} {fill} />{/each}
  </svg>
{/if}

<style>
  .wp { display: block; width: 100%; height: 100%; object-fit: cover; }
</style>
