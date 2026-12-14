import {
  brandIcon,
  matchBrandIcon,
  type BrandIcon,
  type RailIconName,
} from "@aelytud/kronos-ui";
import type { PortalApp } from "$lib/types/portal.js";

const norm = (s: string): string =>
  s
    .toLowerCase()
    .normalize("NFKD")
    .replace(/[^a-z0-9]/g, "");

const UI_ICON_MAP: Record<string, RailIconName> = {
  // Aliases from Iconify / Lucide / MDI names used in config examples
  "folder-kanban": "folder",
  film: "play",
  tv: "monitor",
  video: "play",
  headphones: "music",
  wrench: "settings",
  "layout-grid": "grid",
  "shield-alert": "shield",
  "key-round": "key",
  "book-open": "book",
  utensils: "cooking-pot",
  // Direct RailIconName values
  server: "server",
  cpu: "cpu",
  folder: "folder",
  globe: "globe",
  database: "database",
  shield: "shield",
  home: "home",
  book: "book",
  box: "box",
  network: "network",
  terminal: "terminal",
  key: "key",
  lock: "lock",
  cloud: "cloud",
  settings: "settings",
  activity: "activity",
  chart: "chart",
  wifi: "wifi",
  router: "router",
  plug: "plug",
  calendar: "calendar",
  clock: "clock",
  "file-text": "file-text",
  link: "link",
  play: "play",
  users: "users",
  user: "user",
  bell: "bell",
  layers: "layers",
  bookmark: "bookmark",
  star: "star",
  music: "music",
  gamepad: "gamepad",
  monitor: "monitor",
  image: "image",
  camera: "camera",
  code: "code",
  "hard-drive": "hard-drive",
  "git-branch": "git-branch",
  mail: "mail",
  file: "file",
  archive: "archive",
  flame: "flame",
  lightbulb: "lightbulb",
  thermometer: "thermometer",
  gauge: "gauge",
  container: "container",
};

const KRONOS_FALLBACK_ICONS: Record<string, RailIconName> = {
  homemanager: "home",
  halcyon: "gamepad",
  keto: "monitor",
  autoland: "layers",
};

/** Appends `?theme=light|dark` to proxied Autoland icon URLs so themed `%(theme)s` icons match the active theme. */
export function iconUrlForTheme(url: string, theme: "light" | "dark"): string {
  if (!url.startsWith("/api/v1/icons/")) {
    return url;
  }
  const sep = url.includes("?") ? "&" : "?";
  return `${url}${sep}theme=${theme}`;
}

/** Resolves a brand icon from `app.iconName` (if a brand slug) or heuristics on name, URL, slug, and tags. */
export function resolveBrandIcon(app: PortalApp): BrandIcon | null {
  if (app.iconName) {
    const raw = app.iconName.trim().toLowerCase();
    const direct = brandIcon(raw) ?? brandIcon(norm(app.iconName));
    if (direct) return direct;
  }
  return matchBrandIcon({
    name: app.name,
    url: app.launchUrl,
    slug: app.slug,
    tags: app.tags,
  });
}

/** Resolves a `kronos-ui` UI icon from `i-*` / Iconify names or known Kronos app slugs when no brand mark exists. */
export function resolveFallbackUiIcon(app: PortalApp): RailIconName | null {
  if (app.iconName) {
    const stripped = app.iconName
      .trim()
      .toLowerCase()
      .replace(/^(?:i-lucide-|i-ph-|i-mdi-|lucide:|mdi:|ph:)/, "");
    const mapped = UI_ICON_MAP[stripped];
    if (mapped) return mapped;
  }
  return (
    KRONOS_FALLBACK_ICONS[norm(app.slug)] ??
    KRONOS_FALLBACK_ICONS[norm(app.name)] ??
    null
  );
}
