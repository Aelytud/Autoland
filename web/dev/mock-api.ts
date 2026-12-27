/*
 * Fake Autoland API for UI work without Authentik: `npm run dev:mock`. A homelab-sized app list
 * with a few health states; the status stream answers with one snapshot.
 */
import { MockError, MockRouter, authRoutes, iso, mockPlugin } from './mock-kit';

const APPS: [slug: string, name: string, url: string, group: string, extra?: Record<string, unknown>][] = [
  ['immich', 'Immich', 'https://photos.example.com', 'media'],
  ['jellyfin', 'Jellyfin', 'https://media.example.com', 'media'],
  ['navidrome', 'Navidrome', 'https://music.example.com', 'media'],
  ['nextcloud', 'Nextcloud', 'https://cloud.example.com', 'files'],
  ['paperless', 'Paperless-ngx', 'https://docs.example.com', 'files'],
  ['vaultwarden', 'Vaultwarden', 'https://vault.example.com', 'tools', { badge: 'Important' }],
  ['mealie', 'Mealie', 'https://recipes.example.com', 'tools'],
  ['homemanager', 'Homemanager', 'https://homemanager.example.com', 'home'],
  ['home-assistant', 'Home Assistant', 'https://ha.example.com', 'home'],
  ['halcyon', 'Halcyon', 'https://games.example.com', 'together'],
  ['keto', 'Keto', 'https://keto.example.com', 'together'],
  ['cloud-gaming', 'Cloud gaming', 'https://keto.example.com/?q=gaming', 'together'],
  ['acheron', 'Acheron', 'https://stream.example.com', 'media'],
  ['seafile', 'Seafile', 'https://drive.example.com', 'files', { description: 'Documents', badge: null }],
  ['aiostreams', 'AIOStreams', 'https://aio.example.com', 'Applications'],
  ['headlamp', 'Headlamp', 'https://kube.example.com', 'Applications'],
  ['timetable', 'A small tool with a rather long name', 'https://a-rather-long-host-name.tools.example.com', 'tools', { description: 'Written by a friend. It has a description that needs more than one line in most places where it is shown.' }],
  ['gitlab', 'GitLab', 'https://git.example.com', 'dev'],
  ['grafana', 'Grafana', 'https://grafana.example.com', 'admin'],
  ['proxmox', 'Proxmox', 'https://pve.example.com:8006', 'admin'],
  ['argocd', 'Argo CD', 'https://argocd.example.com', 'admin']
];

const apps = APPS.map(([slug, name, launchUrl, group, extra], i) => ({
  id: `app-${slug}`,
  slug,
  source: 'authentik',
  name,
  group,
  launchUrl,
  openInNewTab: false,
  iconUrl: null,
  iconName: null,
  description: null,
  publisher: null,
  tags: [],
  badge: null,
  sortOrder: i,
  probeDisabled: false,
  ...extra
}));

const health = Object.fromEntries(
  apps.map((a) => [
    a.id,
    { id: a.id, state: a.slug === 'navidrome' ? 'degraded' : 'up', httpStatus: 200, latencyMs: a.slug === 'navidrome' ? 2400 : 40, checkedAt: iso(20_000), message: null }
  ])
);

let guides: Record<string, unknown>[] = [
  { id: 'g1', title: 'Photos of the summer party', description: 'Upload them to the shared album.', badge: null, appSlug: 'immich', destinationName: 'Shared album', url: null, groups: ['family'], sortOrder: 0 },
  { id: 'g2', title: 'Tax papers', description: null, badge: '25 GB free', appSlug: null, destinationName: 'Folder of the household', url: 'https://drive.example.com/tax', groups: [], sortOrder: 1 }
];
/** The start page as it was saved last; gone when the server stops. */
let home: unknown = null;

const r = new MockRouter();
authRoutes(r);
r.get('/api/v1/settings', () => ({
  portal: { title: 'Autoland', subtitle: '', defaultDensity: 'grid', authentikUserSettingsUrl: 'https://auth.example.com/if/user/', authentikAdminUrl: 'https://auth.example.com/if/admin/' },
  widgets: { greetingEnabled: true, clockFormat: '24h', showStatsSummary: true, keto: { enabled: false, mode: 'server_proxy', publicUrl: null }, available: ['weather', 'feed', 'cluster'] },
  rbacPersistent: true
}));
r.get('/api/v1/portal', () => ({
  apps,
  groups: [...new Set(apps.map((a) => a.group))].map((g) => ({ name: g, title: g[0]!.toUpperCase() + g.slice(1), icon: null })),
  guides,
  health,
  healthEnabled: true,
  refreshedAt: iso()
}));
r.get('/api/v1/widgets/keto', () => ({ enabled: false, mode: 'server_proxy', available: false, publicUrl: null, workspaces: [] }));
r.get('/api/v1/home', () => ({ home }));
r.put('/api/v1/home', ({ body }) => {
  home = body;
});
r.get('/api/v1/guides', () => ({ guides, persistent: true, availableGroups: ['family', 'friends', 'admins'] }));
r.post('/api/v1/guides', ({ body }) => {
  guides = [...guides, { id: `g${Date.now()}`, ...body }];
  return guides.at(-1);
});
r.patch('/api/v1/guides/:id', ({ params, body }) => {
  guides = guides.map((g) => (g.id === params.id ? { ...g, ...body } : g));
  return guides.find((g) => g.id === params.id);
});
r.delete('/api/v1/guides/:id', ({ params }) => {
  guides = guides.filter((g) => g.id !== params.id);
});
r.get('/api/v1/widgets/places', ({ query }) =>
  [
    { name: 'Bern', region: 'Bern', country: 'Switzerland', lat: 46.95, lon: 7.45 },
    { name: 'Berlin', region: 'Berlin', country: 'Germany', lat: 52.52, lon: 13.4 },
    { name: 'Bergen', region: 'Vestland', country: 'Norway', lat: 60.39, lon: 5.32 }
  ].filter((p) => p.name.toLowerCase().startsWith((query.get('q') ?? '').toLowerCase()))
);
r.get('/api/v1/widgets/weather', () => {
  const day = (n: number) => iso(-n * 86_400_000).slice(0, 10);
  const hour = new Date().toISOString().slice(0, 13);
  return {
    current: { time: `${hour}:00`, temperature_2m: 3.4, apparent_temperature: 0.2, weather_code: 71, wind_speed_10m: 14, relative_humidity_2m: 86, is_day: 1 },
    hourly: { time: Array.from({ length: 24 }, (_, i) => iso(-i * 3_600_000).slice(0, 13) + ':00'), temperature_2m: Array.from({ length: 24 }, (_, i) => 3 - i / 3), precipitation_probability: Array.from({ length: 24 }, (_, i) => (i * 7) % 90), weather_code: Array.from({ length: 24 }, (_, i) => [71, 73, 3, 2, 1, 0][i % 6]) },
    daily: { time: [0, 1, 2, 3, 4, 5, 6].map(day), weather_code: [71, 73, 3, 61, 1, 0, 95], temperature_2m_max: [4, 2, 5, 7, 6, 3, -11], temperature_2m_min: [-2, -4, 0, 2, 1, -3, -14], precipitation_probability_max: [80, 90, 20, 65, 5, 0, null], sunrise: [`${day(0)}T08:08`], sunset: [`${day(0)}T16:42`] }
  };
});
r.get('/api/v1/widgets/feed', ({ query }) => {
  const url = query.get('url') ?? '';
  if (url.includes('broken')) throw new MockError(502, 'feed_unavailable', 'This address is no feed.');
  const host = new URL(url).hostname;
  return {
    title: host,
    items: Array.from({ length: 20 }, (_, i) => ({
      title: ['Release notes for the new version', 'What changed in the network over the winter and why it took so long to get it right', 'Short news', 'Ten recipes for cold evenings'][i % 4],
      url: `https://${host}/${i}`,
      date: iso(i * 5_400_000 + host.length * 60_000),
      text: i % 3 ? 'The first lines of the article, long enough to need a second line in most of the places where it can be shown.' : null,
      image: null
    }))
  };
});
r.get('/api/v1/widgets/cluster', () => ({
  nodes: [{ name: 'k8s-main-01', ready: true, cpuPct: 37.2, memoryPct: 91.4, temperature: 58 }],
  storageUsedBytes: 1.31e12,
  storageTotalBytes: 3.6e12,
  alerts: [{ name: 'KubePodCrashLooping', severity: 'critical', count: 2 }, { name: 'NodeMemoryHighUtilization', severity: 'warning', count: 1 }]
}));
r.get('/api/v1/access', () => ({ groups: [], apps: [] }));
// No live status stream in the mock: 503 tells the page to stop retrying.
r.get('/api/v1/status/events', () => {
  throw new MockError(503, 'unavailable', 'no status stream in the mock');
});

export function mockApi() {
  return mockPlugin('autoland-mock', r);
}
