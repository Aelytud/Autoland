export type DensityMode = "grid" | "compact";
export type ClockFormat = "24h" | "12h";
export type HealthState = "up" | "degraded" | "down" | "unknown" | "disabled";
export type AppSource = "authentik" | "bookmark";

export interface PortalMetadataDto {
  title: string;
  subtitle: string;
  defaultDensity: DensityMode;
  authentikUserSettingsUrl: string | null;
  authentikAdminUrl: string | null;
}

export interface KetoWidgetMetaDto {
  enabled: boolean;
  mode: "server_proxy" | "browser_direct";
  publicUrl: string | null;
}

export interface WidgetMetadataDto {
  greetingEnabled: boolean;
  clockFormat: ClockFormat;
  showStatsSummary: boolean;
  keto: KetoWidgetMetaDto;
  /** Widgets that need the server and are set up for this person. */
  available?: string[];
}

/** `GET /api/v1/settings` – the user comes from `session.user`. */
export interface SettingsResponse {
  portal: PortalMetadataDto;
  widgets: WidgetMetadataDto;
  rbacPersistent?: boolean;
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

export interface GuideEntry {
  id: string;
  title: string;
  description?: string | null;
  appSlug?: string | null;
  destinationName: string;
  url?: string | null;
  badge?: string | null;
  groups: string[];
  sortOrder: number;
}

export interface UpsertGuideRequest {
  title: string;
  description?: string | null;
  appSlug?: string | null;
  destinationName: string;
  url?: string | null;
  badge?: string | null;
  groups: string[];
  sortOrder: number;
}

export interface GuidesResponse {
  guides: GuideEntry[];
  persistent: boolean;
  availableGroups: string[];
}

export interface PortalResponse {
  apps: PortalApp[];
  groups: PortalGroup[];
  guides?: GuideEntry[];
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
  mode: "server_proxy" | "browser_direct";
  available: boolean;
  publicUrl: string | null;
  workspaces: KetoWorkspaceSummary[];
}

export interface Weather {
  current: {
    time: string;
    temperature_2m: number;
    apparent_temperature: number;
    weather_code: number;
    wind_speed_10m: number;
    relative_humidity_2m: number;
    is_day: number;
  };
  hourly: { time: string[]; temperature_2m: number[]; precipitation_probability: (number | null)[]; weather_code: number[] };
  daily: {
    time: string[];
    weather_code: number[];
    temperature_2m_max: number[];
    temperature_2m_min: number[];
    precipitation_probability_max: (number | null)[];
    sunrise: string[];
    sunset: string[];
  };
}

export interface Feed {
  title: string;
  items: FeedItem[];
}

export interface FeedItem {
  title: string;
  url: string;
  date: string | null;
  /** The first lines, without markup. */
  text: string | null;
  image: string | null;
}

/** A town, as the weather service knows it. */
export interface Place {
  name: string;
  region?: string | null;
  country?: string | null;
  lat: number;
  lon: number;
}

export interface Cluster {
  nodes: { name: string; ready: boolean; cpuPct: number | null; memoryPct: number | null; temperature: number | null }[];
  storageUsedBytes: number | null;
  storageTotalBytes: number | null;
  alerts: { name: string; severity: string; count: number }[];
}
