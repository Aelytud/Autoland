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
  'cloud-gaming': '/logos/cloud-gaming.svg',
  acheron: '/logos/acheron.svg',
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
  return list.filter(Boolean);
}
