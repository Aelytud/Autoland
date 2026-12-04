import { pushToast } from '@aelytud/kronos-ui';
import { autolandApi, extractErrorMessage, isUnauthorizedError } from '../api/autoland.js';
import type {
  DensityMode,
  MeResponse,
  PortalResponse,
  TargetHealth
} from '../types/autoland.js';

interface StoredPortalPrefs {
  pinnedIds: string[];
  recentIds: string[];
  density?: DensityMode;
}

const MAX_RECENTS = 8;

let me = $state<MeResponse | null>(null);
let portal = $state<PortalResponse | null>(null);
let selectedGroup = $state<string>('All');
let loading = $state<boolean>(true);
let refreshing = $state<boolean>(false);
let authRequired = $state<boolean>(false);
let error = $state<string | null>(null);

let pinnedIds = $state<string[]>([]);
let recentIds = $state<string[]>([]);
let density = $state<DensityMode>('compact');
let loadedPrefsForUid: string | undefined;

let stopSse: (() => void) | null = null;

function storageKey(uid: string | null): string {
  return `autoland:portal:prefs:${uid || 'anon'}`;
}

function loadPrefs(uid: string | null, defaultDensity: DensityMode): void {
  const key = uid || 'anon';
  if (loadedPrefsForUid === key) return;
  loadedPrefsForUid = key;

  if (typeof localStorage === 'undefined') {
    pinnedIds = [];
    recentIds = [];
    density = defaultDensity;
    return;
  }

  try {
    const raw = localStorage.getItem(storageKey(uid));
    if (!raw) {
      pinnedIds = [];
      recentIds = [];
      density = defaultDensity;
      return;
    }
    const parsed = JSON.parse(raw) as Partial<StoredPortalPrefs>;
    pinnedIds = Array.isArray(parsed.pinnedIds)
      ? parsed.pinnedIds.filter((s): s is string => typeof s === 'string')
      : [];
    recentIds = Array.isArray(parsed.recentIds)
      ? parsed.recentIds.filter((s): s is string => typeof s === 'string').slice(0, MAX_RECENTS)
      : [];
    density =
      parsed.density === 'compact' || parsed.density === 'grid'
        ? parsed.density
        : defaultDensity;
  } catch {
    pinnedIds = [];
    recentIds = [];
    density = defaultDensity;
  }
}

function persistPrefs(): void {
  if (typeof localStorage === 'undefined') return;
  try {
    const payload: StoredPortalPrefs = {
      pinnedIds,
      recentIds,
      density
    };
    localStorage.setItem(storageKey(me?.principal.uid ?? null), JSON.stringify(payload));
  } catch {
    // ignore storage quota errors
  }
}

export function closeSse(): void {
  stopSse?.();
  stopSse = null;
}

export async function loadPortal(forceRefresh = false): Promise<void> {
  if (forceRefresh) {
    refreshing = true;
  } else {
    loading = true;
  }
  error = null;
  authRequired = false;

  try {
    const [meRes, portalRes] = await Promise.all([
      autolandApi.getMe(),
      autolandApi.getPortal(forceRefresh)
    ]);
    me = meRes;
    portal = portalRes;
    loadPrefs(meRes.principal.uid, meRes.portal.defaultDensity ?? 'compact');

    if (!portalRes.healthEnabled) {
      closeSse();
    } else if (!stopSse) {
      stopSse = autolandApi.subscribeStatusEvents({
        onSnapshot(snap) {
          if (portal) {
            portal = { ...portal, health: snap };
          }
        },
        onUpdate(update: TargetHealth) {
          if (portal) {
            portal = {
              ...portal,
              health: { ...portal.health, [update.id]: update }
            };
          }
        }
      });
    }
    if (forceRefresh) {
      pushToast({ title: 'Catalog refreshed', tone: 'success' });
    }
  } catch (err) {
    if (isUnauthorizedError(err)) {
      closeSse();
      authRequired = true;
      me = null;
      portal = null;
    } else {
      error = extractErrorMessage(err);
    }
  } finally {
    loading = false;
    refreshing = false;
  }
}

export function getMeState(): MeResponse | null {
  return me;
}

export function getPortalState(): PortalResponse | null {
  return portal;
}

export function getSelectedGroup(): string {
  return selectedGroup;
}

export function setSelectedGroup(group: string): void {
  selectedGroup = group;
}

export function isPortalLoading(): boolean {
  return loading;
}

export function isPortalRefreshing(): boolean {
  return refreshing;
}

export function isAuthRequired(): boolean {
  return authRequired;
}

export function getPortalError(): string | null {
  return error;
}

export function getPinnedIds(): string[] {
  return pinnedIds;
}

export function getRecentIds(): string[] {
  return recentIds;
}

export function getDensity(): DensityMode {
  return density;
}

export function isPinned(id: string): boolean {
  return pinnedIds.includes(id);
}

export function togglePin(id: string): void {
  if (isPinned(id)) {
    pinnedIds = pinnedIds.filter((item) => item !== id);
  } else {
    pinnedIds = [...pinnedIds, id];
  }
  persistPrefs();
}

export function recordLaunch(id: string): void {
  recentIds = [id, ...recentIds.filter((item) => item !== id)].slice(0, MAX_RECENTS);
  persistPrefs();
}

export function toggleDensity(): void {
  density = density === 'grid' ? 'compact' : 'grid';
  persistPrefs();
}
