/**
 * TEMPORARY mock backend for local UI work (see DataSourceBanner): a homelab app catalog
 * with groups, health and the Keto widget. The Kronos apps point at the other local dev
 * servers so the hub can be clicked through end to end.
 */
import { mockUtil, type MockHandler } from '@aelytud/kronos-ui';
import type { KetoWidgetResponse, PortalApp, PortalGroup, PortalResponse, SettingsResponse, TargetHealth } from '../types/portal.js';

let order = 0;
function app(group: string, name: string, launchUrl: string, description: string, opts: Partial<PortalApp> = {}): PortalApp {
  const slug = name.toLowerCase().replace(/[^a-z0-9]+/g, '-');
  return {
    id: `app-${slug}`,
    slug,
    source: 'authentik',
    name,
    group,
    launchUrl,
    openInNewTab: true,
    iconUrl: null,
    iconName: null,
    description,
    publisher: null,
    tags: [],
    badge: null,
    sortOrder: order++,
    probeDisabled: false,
    ...opts
  };
}

const groups: PortalGroup[] = [
  { name: 'kronos', title: 'Kronos', icon: 'layers' },
  { name: 'media', title: 'Media', icon: 'image' },
  { name: 'productivity', title: 'Productivity', icon: 'file-text' },
  { name: 'infrastructure', title: 'Infrastructure', icon: 'server' },
  { name: 'bookmarks', title: 'Bookmarks', icon: 'bookmark' }
];

const apps: PortalApp[] = [
  app('kronos', 'Homemanager', 'http://localhost:5302', 'Lights, climate and energy at home', { iconUrl: '/mock-icons/homemanager.svg', tags: ['home', 'energy'], openInNewTab: false }),
  app('kronos', 'Halcyon', 'http://localhost:5303', 'Game servers on the cluster', { iconUrl: '/mock-icons/halcyon.svg', tags: ['games', 'minecraft'], openInNewTab: false }),
  app('kronos', 'Keto', 'http://localhost:5304', 'Browsers and desktops in a tab', { iconUrl: '/mock-icons/keto.svg', tags: ['workspaces', 'desktop'], openInNewTab: false }),
  app('media', 'Jellyfin', 'https://jellyfin.example.home', 'Films, series and music', { tags: ['video'] }),
  app('media', 'Immich', 'https://photos.example.home', 'Photo backup and albums', { tags: ['photos'] }),
  app('media', 'Navidrome', 'https://music.example.home', 'Music streaming', { tags: ['music'] }),
  app('media', 'Audiobookshelf', 'https://books.example.home', 'Audiobooks and podcasts', { tags: ['books'] }),
  app('productivity', 'Nextcloud', 'https://cloud.example.home', 'Files, calendar and contacts', { tags: ['files', 'calendar'] }),
  app('productivity', 'Paperless', 'https://paperless.example.home', 'Scanned documents, searchable', { tags: ['documents', 'ocr'] }),
  app('productivity', 'Vaultwarden', 'https://vault.example.home', 'Passwords', { tags: ['passwords'] }),
  app('productivity', 'Forgejo', 'https://git.example.home', 'Git repositories', { tags: ['git', 'code'] }),
  app('productivity', 'Mealie', 'https://recipes.example.home', 'Recipes and meal plans', { tags: ['food'] }),
  app('infrastructure', 'Proxmox', 'https://pve.example.home:8006', 'Virtual machines', { tags: ['vm'] }),
  app('infrastructure', 'Grafana', 'https://grafana.example.home', 'Dashboards and alerts', { tags: ['metrics'] }),
  app('infrastructure', 'Authentik', 'https://auth.example.home', 'Sign-in and users', { tags: ['sso', 'users'] }),
  app('infrastructure', 'Longhorn', 'https://longhorn.example.home', 'Cluster storage', { tags: ['storage', 'k8s'] }),
  app('infrastructure', 'Home Router', 'https://192.168.1.1', 'OPNsense firewall', { tags: ['network'], probeDisabled: true }),
  app('bookmarks', 'Cloudflare', 'https://dash.cloudflare.com', 'DNS and tunnels', { source: 'bookmark', probeDisabled: true, tags: ['dns'] }),
  app('bookmarks', 'GitHub', 'https://github.com', 'Code hosting', { source: 'bookmark', probeDisabled: true })
];

function health(): Record<string, TargetHealth> {
  const out: Record<string, TargetHealth> = {};
  for (const a of apps) {
    if (a.probeDisabled) continue;
    const state = a.slug === 'audiobookshelf' ? 'down' : a.slug === 'immich' ? 'degraded' : 'up';
    out[a.id] = {
      id: a.id,
      state,
      httpStatus: state === 'down' ? 502 : 200,
      latencyMs: state === 'down' ? null : state === 'degraded' ? 1840 : 20 + ((a.sortOrder * 37) % 140),
      checkedAt: mockUtil.ago(20_000),
      message: state === 'down' ? 'Bad gateway' : state === 'degraded' ? 'Slow response' : null
    };
  }
  return out;
}

export const autolandMock: Record<string, MockHandler> = {
  'GET /settings': (): SettingsResponse => ({
    portal: { title: 'Autoland', subtitle: 'Everything at home in one place', defaultDensity: 'grid', authentikUserSettingsUrl: 'https://auth.example.home/if/user/', authentikAdminUrl: 'https://auth.example.home/if/admin/' },
    widgets: { greetingEnabled: true, clockFormat: '24h', showStatsSummary: false, keto: { enabled: true, mode: 'server_proxy', publicUrl: 'http://localhost:5304' } }
  }),
  'GET /portal': (): PortalResponse => ({ apps, groups, health: health(), healthEnabled: true, refreshedAt: new Date().toISOString() }),
  'GET /status': () => health(),
  'GET /widgets/keto': (): KetoWidgetResponse => ({
    enabled: true,
    mode: 'server_proxy',
    available: true,
    publicUrl: 'http://localhost:5304',
    workspaces: [
      { name: 'elia-vscode-7f2k', templateRef: 'vscode', displayName: 'VS Code', icon: 'code', phase: 'Ready', desiredState: 'Running', streamUrl: 'http://localhost:5304/workspace/elia-vscode-7f2k', idleShutdownAt: new Date(Date.now() + 52 * 60_000).toISOString() },
      { name: 'elia-firefox-q9x1', templateRef: 'firefox', displayName: 'Firefox', icon: 'globe', phase: 'Ready', desiredState: 'Running', streamUrl: 'http://localhost:5304/workspace/elia-firefox-q9x1', idleShutdownAt: null }
    ]
  })
};
