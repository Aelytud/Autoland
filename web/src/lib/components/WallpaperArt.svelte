<script lang="ts">
  /*
   * The banner picture behind the greeting: one of a few calm landscape photos (free stock
   * photos from Unsplash, see static/images/CREDITS.md), or the person's own picture.
   */
  import type { Wallpaper } from '$lib/prefs.svelte.js';

  interface Props {
    kind: Wallpaper;
    image?: string | null;
    /** A small preview, such as the thumbnails in the Customize drawer. */
    thumb?: boolean;
  }
  let { kind, image = null, thumb = false }: Props = $props();
</script>

{#if kind === 'custom' && image}
  <img class="wp" src={image} alt="" />
{:else if kind !== 'none' && kind !== 'custom'}
  <img
    class="wp"
    src={thumb ? `/images/${kind}-sm.jpg` : `/images/${kind}.jpg`}
    srcset={`/images/${kind}-sm.jpg 640w, /images/${kind}.jpg 1600w`}
    sizes={thumb ? '160px' : '100vw'}
    alt=""
    decoding="async"
  />
{/if}

<style>
  .wp { display: block; width: 100%; height: 100%; object-fit: cover; background: var(--bg-200); }
</style>
