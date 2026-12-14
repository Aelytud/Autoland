// What each known service is *for*, in words for people who do not care what it is called.
// The launcher shows these purposes instead of product names; unknown apps fall back to their
// description. Keys are brand slugs or names, lower case, letters and digits only.
import type { PortalApp } from '$lib/types/portal.js';

export type PurposeKind = 'keep' | 'watch' | 'home' | 'together' | 'more' | 'admin';

export interface Purpose {
  kind: PurposeKind;
  /** A verb phrase: what you do there. */
  title: string;
  /** One plain sentence about it. */
  what: string;
  /** For places that keep things: what belongs there. */
  put?: string;
  /** Extra search words, including German ones. */
  words: string[];
}

const KNOWN: Record<string, Purpose> = {
  nextcloud: { kind: 'keep', title: 'Store and share files', what: 'Your own cloud drive. Open your files on every device and send a link to anyone.', put: 'Any other file, and things you want to share', words: ['files', 'dateien', 'ablegen', 'speichern', 'save', 'upload', 'share', 'teilen', 'calendar', 'kalender', 'contacts', 'kontakte', 'drive', 'cloud'] },
  immich: { kind: 'keep', title: 'Back up your photos', what: 'The phone app saves every photo on its own. Make albums and share them with family.', put: 'Photos and videos from your phone', words: ['photos', 'fotos', 'bilder', 'pictures', 'videos', 'backup', 'album', 'handy', 'phone'] },
  paperless: { kind: 'keep', title: 'File letters and scans', what: 'Scan a letter or drop in a PDF. It becomes searchable, and the paper can go.', put: 'Letters, bills, contracts and receipts', words: ['documents', 'dokumente', 'scan', 'scannen', 'rechnung', 'bill', 'invoice', 'brief', 'letter', 'pdf', 'vertrag', 'contract', 'steuer', 'tax'] },
  paperlessngx: { kind: 'keep', title: 'File letters and scans', what: 'Scan a letter or drop in a PDF. It becomes searchable, and the paper can go.', put: 'Letters, bills, contracts and receipts', words: ['documents', 'dokumente', 'scan', 'rechnung', 'brief', 'pdf', 'vertrag'] },
  vaultwarden: { kind: 'keep', title: 'Keep your passwords', what: 'One safe place for every password. Works with the Bitwarden app and browser add-on.', put: 'Passwords, PINs and secret notes', words: ['passwords', 'passwort', 'passwörter', 'login', 'pin', 'secret', 'geheim', 'bitwarden'] },
  bitwarden: { kind: 'keep', title: 'Keep your passwords', what: 'One safe place for every password, on every device.', put: 'Passwords, PINs and secret notes', words: ['passwords', 'passwort', 'login', 'pin'] },
  jellyfin: { kind: 'watch', title: 'Watch films and series', what: 'Everything on the shelf, on the TV, the laptop or the phone.', words: ['film', 'filme', 'movie', 'movies', 'serie', 'series', 'tv', 'fernsehen', 'video', 'schauen', 'watch'] },
  plex: { kind: 'watch', title: 'Watch films and series', what: 'Everything on the shelf, on the TV, the laptop or the phone.', words: ['film', 'movie', 'serie', 'tv', 'watch'] },
  navidrome: { kind: 'watch', title: 'Listen to music', what: 'The whole music collection, streamed to any player.', words: ['music', 'musik', 'songs', 'lieder', 'hören', 'listen', 'album'] },
  audiobookshelf: { kind: 'watch', title: 'Audiobooks and podcasts', what: 'Pick up where you stopped, on any device.', words: ['audiobook', 'hörbuch', 'hörbücher', 'podcast', 'books', 'bücher', 'listen'] },
  mealie: { kind: 'home', title: 'Find a recipe', what: 'Family recipes, a plan for the week and the shopping list that comes with it.', words: ['recipe', 'rezept', 'rezepte', 'kochen', 'cook', 'essen', 'food', 'einkaufen', 'shopping'] },
  homemanager: { kind: 'home', title: 'Lights and heating', what: 'Switch lights, set the heating and see how much power the house uses.', words: ['licht', 'light', 'lights', 'heizung', 'heating', 'strom', 'energy', 'energie', 'smart home'] },
  homeassistant: { kind: 'home', title: 'Lights and heating', what: 'Switch lights, set the heating and see what the house is doing.', words: ['licht', 'light', 'heizung', 'heating', 'smart home'] },
  halcyon: { kind: 'together', title: 'Play games together', what: 'Wake up the Minecraft or Valheim server and see who is online.', words: ['games', 'spiele', 'spielen', 'play', 'minecraft', 'valheim', 'server', 'zocken'] },
  keto: { kind: 'together', title: 'A computer in your browser', what: 'Open a clean browser or a whole desktop in a tab, from anywhere.', words: ['desktop', 'browser', 'computer', 'rechner', 'workspace', 'remote'] }
};

const ADMIN_SLUGS = new Set(['proxmox', 'grafana', 'authentik', 'longhorn', 'cloudflare', 'forgejo', 'gitea', 'github', 'gitlab', 'opnsense', 'pfsense', 'portainer', 'traefik', 'prometheus', 'uptimekuma', 'pihole', 'adguard', 'kubernetes', 'argocd', 'truenas', 'unraid']);
const ADMIN_TAGS = new Set(['k8s', 'vm', 'network', 'dns', 'sso', 'metrics', 'storage', 'git', 'code', 'monitoring', 'infra']);

export const KINDS: { kind: PurposeKind; title: string }[] = [
  { kind: 'keep', title: 'Keep your things' },
  { kind: 'watch', title: 'Watch and listen' },
  { kind: 'home', title: 'At home' },
  { kind: 'together', title: 'Play and work' },
  { kind: 'more', title: 'More' }
];

const key = (s: string | null | undefined) => (s ?? '').toLowerCase().replace(/[^a-z0-9]/g, '');

/** What an app is for. `brandSlug` is the slug of its matched logo, if any. */
export function purposeOf(a: PortalApp, brandSlug?: string | null): Purpose {
  const hit = KNOWN[key(brandSlug)] ?? KNOWN[key(a.name)] ?? KNOWN[key(a.slug)];
  if (hit) return hit;
  const admin = ADMIN_SLUGS.has(key(brandSlug)) || ADMIN_SLUGS.has(key(a.name)) || a.tags.some((t) => ADMIN_TAGS.has(t.toLowerCase())) || /^(infra|admin|ops)/i.test(a.group);
  return { kind: admin ? 'admin' : 'more', title: a.description || a.name, what: '', words: [] };
}

/** How well a purpose and app answer a search; -1 when not at all. Lower is better. */
export function purposeScore(a: PortalApp, p: Purpose, q: string, groupTitle?: string): number {
  const has = (s: string) => s.toLowerCase().includes(q);
  if (has(p.title) || a.name.toLowerCase().startsWith(q)) return 0;
  if (p.words.some((w) => w.startsWith(q) || q.startsWith(w))) return 1;
  if ((p.put && has(p.put)) || has(a.name)) return 2;
  if (
    has(p.what) ||
    a.tags.some((t) => t.toLowerCase().startsWith(q)) ||
    has(a.description ?? '') ||
    has(a.group) ||
    (groupTitle ? has(groupTitle) : false)
  ) {
    return 3;
  }
  return -1;
}
