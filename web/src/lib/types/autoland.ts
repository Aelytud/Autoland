export type AuthMode = 'oidc' | 'trusted-proxy' | 'dev';
export type DensityMode = 'grid' | 'compact';
export type ClockFormat = '24h' | '12h';
export type HealthState = 'up' | 'degraded' | 'down' | 'unknown' | 'disabled';
export type AppSource = 'authentik' | 'bookmark';

export interface Principal {
  uid: string;
  username: string;
  email: string | null;
  groups: string[];
  isAdmin: boolean;
}

export interface PortalMetadataDto {
  title: string;
  subtitle: string;
  defaultDensity: DensityMode;
  authentikUserSettingsUrl: string | null;
  authentikAdminUrl: string | null;
}

export interface KetoWidgetMetaDto {
  enabled: boolean;
  mode: 'server-proxy' | 'browser-direct';
  publicUrl: string | null;
}

export interface WidgetMetadataDto {
  greetingEnabled: boolean;
  clockFormat: ClockFormat;
  showStatsSummary: boolean;
  keto: KetoWidgetMetaDto;
}

export interface MeResponse {
  principal: Principal;
  authMode: AuthMode;
  portal: PortalMetadataDto;
  widgets: WidgetMetadataDto;
}

export interface PortalApp {
  id: string;
  slug: string;
  source: AppSource;
  name: string;
  group: string;
  launchUrl: string;
  openInNewTab: boolean;
  iconUrl: string | null;
  iconName: string | null;
  description: string | null;
  publisher: string | null;
  tags: string[];
  badge: string | null;
  sortOrder: number;
  probeDisabled: boolean;
}

export interface PortalGroup {
  name: string;
  title: string;
  icon: string | null;
}

export interface TargetHealth {
  id: string;
  state: HealthState;
  httpStatus: number | null;
  latencyMs: number | null;
  checkedAt: string | null;
  message: string | null;
}

export interface PortalResponse {
  apps: PortalApp[];
  groups: PortalGroup[];
  health: Record<string, TargetHealth>;
  healthEnabled: boolean;
  refreshedAt: string;
}

export interface KetoWorkspaceSummary {
  name: string;
  templateRef: string;
  displayName: string;
  icon: string | null;
  phase: string;
  desiredState: string;
  streamUrl: string;
  idleShutdownAt: string | null;
}

export interface KetoWidgetResponse {
  enabled: boolean;
  mode: 'server-proxy' | 'browser-direct';
  available: boolean;
  publicUrl: string | null;
  workspaces: KetoWorkspaceSummary[];
}
