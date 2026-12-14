import { ApiError, errorMessage, pushToast } from "@aelytud/kronos-ui";
import { redirectToLogin } from "../api/client.js";
import { portalApi } from "../api/portal.js";
import { session } from "./session.svelte.js";
import type {
  PortalResponse,
  SettingsResponse,
  TargetHealth,
} from "../types/portal.js";

interface StoredPortalPrefs {
  pinnedIds: string[];
  recentIds: string[];
}

const MAX_RECENTS = 8;

let settings = $state<SettingsResponse | null>(null);
let portal = $state<PortalResponse | null>(null);
let loading = $state<boolean>(true);
let refreshing = $state<boolean>(false);
let error = $state<string | null>(null);
let errorCode = $state<string | null>(null);

let pinnedIds = $state<string[]>([]);
let recentIds = $state<string[]>([]);
let loadedPrefsForUid: string | undefined;

let stopSse: (() => void) | null = null;
let subscribedIds = "";

function storageKey(uid: string | null): string {
  return `autoland:portal:prefs:${uid || "anon"}`;
}

function loadPrefs(uid: string | null): void {
  const key = uid || "anon";
  if (loadedPrefsForUid === key) return;
  loadedPrefsForUid = key;

  if (typeof localStorage === "undefined") {
    pinnedIds = [];
    recentIds = [];
    return;
  }

  try {
    const raw = localStorage.getItem(storageKey(uid));
    if (!raw) {
      pinnedIds = [];
      recentIds = [];
      return;
    }
    const parsed = JSON.parse(raw) as Partial<StoredPortalPrefs>;
    pinnedIds = Array.isArray(parsed.pinnedIds)
      ? parsed.pinnedIds.filter((s): s is string => typeof s === "string")
      : [];
    recentIds = Array.isArray(parsed.recentIds)
      ? parsed.recentIds
          .filter((s): s is string => typeof s === "string")
          .slice(0, MAX_RECENTS)
      : [];
  } catch {
    pinnedIds = [];
    recentIds = [];
  }
}

function persistPrefs(): void {
  if (typeof localStorage === "undefined") return;
  try {
    const payload: StoredPortalPrefs = {
      pinnedIds,
      recentIds,
    };
    localStorage.setItem(
      storageKey(session.user?.subject ?? null),
      JSON.stringify(payload),
    );
  } catch {
    // ignore storage quota errors
  }
}

export function closeSse(): void {
  stopSse?.();
  stopSse = null;
  subscribedIds = "";
}

export async function loadSettings(): Promise<SettingsResponse | null> {
  try {
    const res = await portalApi.getSettings();
    settings = res;
    return res;
  } catch {
    return settings;
  }
}

export function failPortalLoad(err: unknown): void {
  error = errorMessage(err);
  errorCode = err instanceof ApiError ? err.code : null;
  loading = false;
  refreshing = false;
}

export function finishPortalBootstrapWithoutCatalog(): void {
  loading = false;
  refreshing = false;
}

export async function loadPortal(forceRefresh = false): Promise<void> {
  if (forceRefresh) {
    refreshing = true;
  } else {
    loading = true;
  }
  error = null;
  errorCode = null;

  try {
    const fetchSettings = !settings || forceRefresh;
    const [settingsRes, portalRes] = await Promise.all([
      fetchSettings ? portalApi.getSettings() : Promise.resolve(settings),
      portalApi.getPortal(forceRefresh),
    ]);
    if (settingsRes) {
      settings = settingsRes;
    }
    portal = portalRes;
    loadPrefs(session.user?.subject ?? null);

    const nextIds = portalRes.apps
      .map((a) => a.id)
      .sort()
      .join("\0");

    if (!portalRes.healthEnabled) {
      closeSse();
    } else if (forceRefresh || !stopSse || nextIds !== subscribedIds) {
      closeSse();
      subscribedIds = nextIds;
      stopSse = portalApi.subscribeStatusEvents({
        onSnapshot(snap) {
          if (portal) {
            portal = { ...portal, health: snap };
          }
        },
        onUpdate(update: TargetHealth) {
          if (portal) {
            portal = {
              ...portal,
              health: { ...portal.health, [update.id]: update },
            };
          }
        },
        onUnauthorized: redirectToLogin,
      });
    }
    if (forceRefresh) {
      pushToast({ title: "Catalog refreshed", tone: "success" });
    }
  } catch (err) {
    // 401 session errors are handled by the API client (redirect to /login);
    // authentik_credentials_required surfaces here so the user sees an ErrorState.
    error = errorMessage(err);
    errorCode = err instanceof ApiError ? err.code : null;
  } finally {
    loading = false;
    refreshing = false;
  }
}

export async function bootstrapPortal(): Promise<void> {
  error = null;
  errorCode = null;
  loading = true;

  let user = session.user;
  if (!user) {
    try {
      user = await session.load();
    } catch (err) {
      failPortalLoad(err);
      return;
    }
  }

  if (!user) {
    finishPortalBootstrapWithoutCatalog();
    return;
  }

  // Always load portal settings for any authenticated user (e.g. rbac.read-only on /access).
  void loadSettings();

  if (session.isAdmin || session.can("apps.read")) {
    await loadPortal(false);
  } else {
    finishPortalBootstrapWithoutCatalog();
  }
}

export function getSettings(): SettingsResponse | null {
  return settings;
}

export function getPortalState(): PortalResponse | null {
  return portal;
}

export function isPortalLoading(): boolean {
  return loading;
}

export function isPortalRefreshing(): boolean {
  return refreshing;
}

export function getPortalError(): string | null {
  return error;
}

export function getPortalErrorCode(): string | null {
  return errorCode;
}

export function getPinnedIds(): string[] {
  return pinnedIds;
}

export function getRecentIds(): string[] {
  return recentIds;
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
  recentIds = [id, ...recentIds.filter((item) => item !== id)].slice(
    0,
    MAX_RECENTS,
  );
  persistPrefs();
}
