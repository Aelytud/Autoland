<script lang="ts" module>
  /** Picture addresses that failed once; every other tile skips them for this visit. */
  const failed = new Set<string>();

  /** "Home Assistant" -> "home-assistant", the naming of the dashboard-icons set. */
  const kebab = (s: string) =>
    s
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '');

  /**
   * Full-colour logos of self-hosted apps (homarr-labs/dashboard-icons, Apache-2.0), loaded from
   * jsDelivr: GitLab, Immich, Jellyfin and some 2000 others look like themselves, not like a
   * one-colour silhouette.
   */
  export function dashboardIcon(name: string): string {
    return `https://cdn.jsdelivr.net/gh/homarr-labs/dashboard-icons/svg/${name}.svg`;
  }

  const KRONOS_LOGOS: Record<string, string> = {
    keto: '/logos/keto.svg',
    'keto-workspace': '/logos/keto.svg',
    halcyon: '/logos/halcyon.svg',
    'halcyon-panel': '/logos/halcyon.svg',
    homemanager: '/logos/homemanager.svg',
    'home-manager': '/logos/homemanager.svg',
    autoland: '/logos/autoland.svg'
  };

  /** Bundled logos for the Kronos platform apps so they render crisply without CDN fallback. */
  export function kronosLogoOf(
    app: { name: string; slug: string; launchUrl: string; iconName: string | null },
    brandSlug?: string | null
  ): string | null {
    let hostLabel = '';
    try {
      hostLabel = new URL(app.launchUrl).hostname.split('.')[0] ?? '';
    } catch {
      /* not an absolute URL */
    }
    const candidates = [
      app.iconName ? kebab(app.iconName) : '',
      kebab(app.slug),
      kebab(app.name),
      brandSlug ? kebab(brandSlug) : '',
      hostLabel ? kebab(hostLabel) : ''
    ];
    for (const c of candidates) {
      if (c && KRONOS_LOGOS[c]) return KRONOS_LOGOS[c];
    }
    return null;
  }

  /** The app's own SVG/ICO favicons, the last pictures to try before a drawn mark. */
  export function faviconsOf(url: string): string[] {
    try {
      const u = new URL(url);
      return u.protocol === 'https:' || u.protocol === 'http:'
        ? [`${u.origin}/favicon.svg`, `${u.origin}/favicon.ico`]
        : [];
    } catch {
      return [];
    }
  }

  export function logoCandidates(app: { name: string; slug: string; launchUrl: string; iconName: string | null }, brandSlug?: string | null, iconUrl?: string | null): string[] {
    const names = [app.iconName && !app.iconName.includes(':') ? kebab(app.iconName) : '', kebab(app.name), kebab(app.slug), brandSlug ?? ''].filter(Boolean);
    const list = [
      iconUrl ?? '',
      kronosLogoOf(app, brandSlug) ?? '',
      ...[...new Set(names)].map(dashboardIcon),
      ...faviconsOf(app.launchUrl)
    ];
    return list.filter((u) => u && !failed.has(u));
  }
</script>

<script lang="ts">
  /*
   * An app's logo, best picture first: the icon set in Authentik, the app's full-colour logo from
   * the dashboard-icons set, the app's favicon; then the drawn fallback (`fallback` snippet).
   */
  import type { Snippet } from 'svelte';

  interface Props {
    /** Addresses to try in order (see `logoCandidates`). */
    sources: string[];
    /** Dark theme: a logo that is all black (Matrix, GitHub, Notion …) is shown white instead. */
    dark?: boolean;
    /** Size of the picture in px. */
    size: number;
    /** Drawn when no picture loads. */
    fallback: Snippet;
  }

  let { sources, size, dark = false, fallback }: Props = $props();
  let blackMark = $state(false);
  // Failed pictures go into ailed, so the list only ever moves forward; the first entry not
  // known to fail is the one to show.
  let tried = $state(0);
  const src = $derived.by(() => {
    void tried;
    return sources.find((u) => !failed.has(u));
  });

  function fail(): void {
    if (src) failed.add(src);
    blackMark = false;
    tried++;
  }

  /** Pictures we may read back (same site or a CORS-enabled CDN); others stay as they are. */
  const readable = (u: string) => u.startsWith('/') || u.startsWith('https://cdn.jsdelivr.net/');

  /**
   * True when nearly every visible pixel is dark and without colour: a one-colour black logo that
   * would vanish on a dark background.
   */
  function isBlackMark(img: HTMLImageElement): boolean {
    try {
      const n = 24;
      const c = document.createElement('canvas');
      c.width = n;
      c.height = n;
      const ctx = c.getContext('2d', { willReadFrequently: true });
      if (!ctx) return false;
      ctx.drawImage(img, 0, 0, n, n);
      const px = ctx.getImageData(0, 0, n, n).data;
      let seen = 0;
      let dark = 0;
      for (let i = 0; i < px.length; i += 4) {
        if (px[i + 3]! < 128) continue;
        seen++;
        const r = px[i]!, g = px[i + 1]!, b = px[i + 2]!;
        const max = Math.max(r, g, b);
        if (max < 70 && max - Math.min(r, g, b) < 24) dark++;
      }
      return seen > 20 && dark / seen > 0.85;
    } catch {
      return false;
    }
  }

  /** Favicons are often 16 px tiles on white; a tiny one reads better as the drawn mark. */
  function check(e: Event): void {
    const img = e.currentTarget as HTMLImageElement;
    if (src?.endsWith('/favicon.ico') && img.naturalWidth > 0 && img.naturalWidth < 24) {
      fail();
      return;
    }
    blackMark = Boolean(src && readable(src)) && isBlackMark(img);
  }
</script>

{#if src}
  <img
    class="al-logo"
    class:is-inverted={dark && blackMark}
    {src}
    alt=""
    width={size}
    height={size}
    crossorigin={readable(src) ? 'anonymous' : undefined}
    referrerpolicy="no-referrer"
    onerror={fail}
    onload={check}
  />
{:else}
  {@render fallback()}
{/if}

<style>
  .al-logo {
    display: block;
    object-fit: contain;
  }
  /* Black one-colour logo on a dark tile: drawn in the text colour instead. */
  .al-logo.is-inverted {
    filter: invert(1) brightness(0.92);
  }
</style>
