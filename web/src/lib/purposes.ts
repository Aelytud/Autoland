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
  keto: { kind: 'together', title: 'A computer in your browser', what: 'Open a clean browser or a whole desktop in a tab, from anywhere.', words: ['desktop', 'browser', 'computer', 'rechner', 'workspace', 'remote'] },
  cloudgaming: { kind: 'together', title: 'Play in the browser', what: 'Big games in a tab. Nothing to install, any computer will do.', words: ['game', 'games', 'spiel', 'spiele', 'spielen', 'play', 'gaming', 'zocken', 'bfme', 'herr der ringe', 'mittelerde', 'keto'] },
  seafile: { kind: 'keep', title: 'Store and sync files', what: 'Your own cloud drive. Folders stay in sync on every computer, and a link shares them.', put: 'Documents, projects and anything to share', words: ['files', 'dateien', 'drive', 'cloud', 'sync', 'upload', 'share', 'teilen', 'ordner', 'folder'] },
  matrix: { kind: 'together', title: 'Chat with family and friends', what: 'Private messages and group chats, encrypted end to end. Use the Element app on the phone.', words: ['chat', 'messages', 'nachrichten', 'schreiben', 'element', 'gruppe', 'group', 'call', 'anruf'] },
  element: { kind: 'together', title: 'Chat with family and friends', what: 'Private messages and group chats, encrypted end to end. Use the Element app on the phone.', words: ['chat', 'messages', 'nachrichten', 'matrix', 'gruppe', 'group'] },
  aiostreams: { kind: 'admin', title: 'Sources for Stremio', what: 'Gathers the streams of all your Stremio add-ons into one sorted list.', words: ['stremio', 'streams', 'addon', 'film', 'movie', 'serie'] },
  acheron: { kind: 'watch', title: 'Watch films and series', what: 'Films and series, the ones on the shelf and all the others, in the browser.', words: ['film', 'filme', 'movie', 'movies', 'serie', 'serien', 'series', 'tv', 'stream', 'streaming', 'netflix', 'schauen', 'watch', 'kino'] },
  jellyseerr: { kind: 'watch', title: 'Ask for a film or series', what: 'Search for a title and request it; it shows up in the library once it is there.', words: ['request', 'wunsch', 'film', 'movie', 'serie'] },
  overseerr: { kind: 'watch', title: 'Ask for a film or series', what: 'Search for a title and request it; it shows up in the library once it is there.', words: ['request', 'wunsch', 'film', 'movie', 'serie'] },
  netbird: { kind: 'more', title: 'Reach home from anywhere', what: 'Connects your laptop and phone to the home network over a private VPN.', words: ['vpn', 'remote', 'unterwegs', 'away', 'network', 'netzwerk', 'zugang', 'access'] },
  ntfy: { kind: 'more', title: 'Notifications on your phone', what: 'Servers, scripts and the house send their alerts here, and the ntfy app pushes them to you.', words: ['notify', 'notification', 'push', 'benachrichtigung', 'alert', 'phone', 'handy'] },
  autoland: { kind: 'more', title: 'This start page', what: 'Every app you may use in one place. Star the ones you use most.', words: ['start', 'portal', 'apps', 'launcher'] },
  gitlab: { kind: 'together', title: 'Code and pipelines', what: 'Repositories, merge requests, CI pipelines and the container registry.', words: ['git', 'code', 'repo', 'ci', 'pipeline', 'registry'] },
  forgejo: { kind: 'together', title: 'Code repositories', what: 'Git repositories, issues and pull requests.', words: ['git', 'code', 'repo'] },
  gitea: { kind: 'together', title: 'Code repositories', what: 'Git repositories, issues and pull requests.', words: ['git', 'code', 'repo'] },
  grafana: { kind: 'admin', title: 'Dashboards and alerts', what: 'Graphs for every server and service, and the alerts when something breaks.', words: ['metrics', 'monitoring', 'dashboard', 'graph', 'alert', 'logs'] },
  prometheus: { kind: 'admin', title: 'Raw metrics', what: 'The numbers behind the dashboards, queried directly.', words: ['metrics', 'monitoring', 'query'] },
  uptimekuma: { kind: 'admin', title: 'Is everything up?', what: 'Checks every service around the clock and shows what went down and when.', words: ['uptime', 'status', 'monitoring', 'down'] },
  headlamp: { kind: 'admin', title: 'Manage the cluster', what: 'What runs in Kubernetes: workloads, logs, events, and changes to them.', words: ['kubernetes', 'k8s', 'cluster', 'pods', 'logs'] },
  kubernetes: { kind: 'admin', title: 'Manage the cluster', what: 'What runs in Kubernetes: workloads, logs, events, and changes to them.', words: ['kubernetes', 'k8s', 'cluster', 'pods'] },
  hubble: { kind: 'admin', title: 'Network traffic', what: 'A live map of which service talks to which inside the cluster, and what gets dropped.', words: ['network', 'netzwerk', 'traffic', 'cilium', 'flows'] },
  cilium: { kind: 'admin', title: 'Network traffic', what: 'A live map of which service talks to which inside the cluster, and what gets dropped.', words: ['network', 'traffic', 'hubble'] },
  authentik: { kind: 'admin', title: 'Users and sign-in', what: 'Accounts, groups, and who may open which app.', words: ['users', 'benutzer', 'login', 'sso', 'groups', 'gruppen', 'password'] },
  longhorn: { kind: 'admin', title: 'Disks and backups', what: 'The volumes of the cluster, their copies and their backups.', words: ['storage', 'volume', 'disk', 'backup', 'speicher'] },
  proxmox: { kind: 'admin', title: 'Virtual machines', what: 'The hosts below the cluster, their VMs and containers.', words: ['vm', 'host', 'hypervisor', 'container', 'lxc'] },
  truenas: { kind: 'admin', title: 'Storage server', what: 'Pools, shares and snapshots of the NAS.', words: ['nas', 'storage', 'share', 'zfs'] },
  portainer: { kind: 'admin', title: 'Containers', what: 'Start, stop and inspect Docker containers.', words: ['docker', 'container'] },
  traefik: { kind: 'admin', title: 'Routes and certificates', what: 'Which address leads to which service, and its certificates.', words: ['proxy', 'routes', 'tls', 'ingress'] },
  argocd: { kind: 'admin', title: 'Deployments from git', what: 'What git says should run, and whether the cluster matches.', words: ['gitops', 'deploy'] },
  pihole: { kind: 'admin', title: 'Ad blocking and DNS', what: 'Blocks ads for the whole network and answers its name lookups.', words: ['dns', 'ads', 'werbung'] },
  adguard: { kind: 'admin', title: 'Ad blocking and DNS', what: 'Blocks ads for the whole network and answers its name lookups.', words: ['dns', 'ads', 'werbung'] },
  opnsense: { kind: 'admin', title: 'Firewall and router', what: 'Rules, VPNs and the internet connection.', words: ['firewall', 'router', 'network'] },
  pfsense: { kind: 'admin', title: 'Firewall and router', what: 'Rules, VPNs and the internet connection.', words: ['firewall', 'router', 'network'] },
  unifi: { kind: 'admin', title: 'Network devices', what: 'Switches, access points and who is connected.', words: ['wifi', 'wlan', 'network', 'switch'] }
};

const ADMIN_SLUGS = new Set(['proxmox', 'grafana', 'authentik', 'longhorn', 'cloudflare', 'github', 'opnsense', 'pfsense', 'portainer', 'traefik', 'prometheus', 'uptimekuma', 'pihole', 'adguard', 'kubernetes', 'argocd', 'truenas', 'unraid']);
const ADMIN_TAGS = new Set(['k8s', 'vm', 'network', 'dns', 'sso', 'metrics', 'storage', 'git', 'code', 'monitoring', 'infra']);

/** Groups in Authentik that say who an app is for. */
const ADMIN_GROUP = /^(admin|infra|ops|monitoring)/i;
const EVERYONE_GROUP = /^(apps?|every(one|day)|family)\b/i;

const key = (s: string | null | undefined) => (s ?? '').toLowerCase().replace(/[^a-z0-9]/g, '');

/** What an app is for. `brandSlug` is the slug of its matched logo, if any. */
export function purposeOf(a: PortalApp, brandSlug?: string | null): Purpose {
  const hit = KNOWN[key(brandSlug)] ?? KNOWN[key(a.name)] ?? KNOWN[key(a.slug)];
  // The group in Authentik decides; without one that says it, admin tools are recognised by what they are.
  const isAdmin = ADMIN_GROUP.test(a.group) || (!EVERYONE_GROUP.test(a.group) && (hit ? hit.kind === 'admin' : ADMIN_SLUGS.has(key(brandSlug)) || ADMIN_SLUGS.has(key(a.name)) || a.tags.some((t) => ADMIN_TAGS.has(t.toLowerCase()))));
  // An admin tool that is there for everybody (the own account in Authentik): the text for admins would be wrong.
  if (hit && hit.kind === 'admin' && !isAdmin) return { kind: 'more', title: a.name, what: a.description ?? hit.what, words: hit.words };
  if (hit) return { ...hit, kind: isAdmin ? 'admin' : hit.kind };
  // Unknown app: its name, and the description from Authentik as the sentence under it.
  return { kind: isAdmin ? 'admin' : 'more', title: a.name, what: a.description ?? '', words: [] };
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
