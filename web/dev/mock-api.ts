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
  ['gitlab', 'GitLab', 'https://git.example.com', 'dev'],
  ['grafana', 'Grafana', 'https://grafana.example.com', 'admin'],
  ['proxmox', 'Proxmox', 'https://pve.example.com:8006', 'admin'],
  ['authentik', 'Authentik', 'https://auth.example.com', 'admin'],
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

const r = new MockRouter();
authRoutes(r);
r.get('/api/v1/settings', () => ({
  portal: { title: 'Autoland', subtitle: '', defaultDensity: 'grid', authentikUserSettingsUrl: 'https://auth.example.com/if/user/', authentikAdminUrl: 'https://auth.example.com/if/admin/' },
  widgets: { greetingEnabled: true, clockFormat: '24h', showStatsSummary: true, keto: { enabled: false, mode: 'server_proxy', publicUrl: null } },
  rbacPersistent: true
}));
r.get('/api/v1/portal', () => ({
  apps,
  groups: [...new Set(apps.map((a) => a.group))].map((g) => ({ name: g, title: g[0]!.toUpperCase() + g.slice(1), icon: null })),
  health,
  healthEnabled: true,
  refreshedAt: iso()
}));
r.get('/api/v1/widgets/keto', () => ({ enabled: false, mode: 'server_proxy', available: false, publicUrl: null, workspaces: [] }));
r.get('/api/v1/access', () => ({ groups: [], apps: [] }));
// No live status stream in the mock: 503 tells the page to stop retrying.
r.get('/api/v1/status/events', () => {
  throw new MockError(503, 'unavailable', 'no status stream in the mock');
});

export function mockApi() {
  return mockPlugin('autoland-mock', r);
}
