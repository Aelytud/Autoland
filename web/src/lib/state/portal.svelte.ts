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
let generation = 0;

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
  generation++;
  stopSubscription();
}

function stopSubscription(): void {
  stopSse?.();
  stopSse = null;
  subscribedIds = "";
}

async function loadSettings(): Promise<void> {
  const current = generation;
  try {
    const res = await portalApi.getSettings();
    if (generation === current) settings = res;
  } catch {
    // Keep the current preferences if settings are temporarily unavailable.
  }
}

export function failPortalLoad(err: unknown): void {
  error = errorMessage(err);
  errorCode = err instanceof ApiError ? err.code : null;
  loading = false;
  refreshing = false;
}

export function finishLoading(): void {
  loading = false;
  refreshing = false;
}

export async function loadPortal(forceRefresh = false): Promise<void> {
  const current = ++generation;
  if (forceRefresh) {
    refreshing = true;
  } else {
    loading = true;
  }
  error = null;
  errorCode = null;

  try {
    const [portalRes] = await Promise.all([
      portalApi.getPortal(forceRefresh),
      !settings || forceRefresh ? loadSettings() : undefined,
    ]);
    if (current !== generation) return;
    portal = portalRes;
    loadPrefs(session.user?.subject ?? null);

    const nextIds = portalRes.apps
      .map((a) => a.id)
      .sort()
      .join("\0");

    if (!portalRes.healthEnabled) {
      stopSubscription();
    } else if (forceRefresh || !stopSse || nextIds !== subscribedIds) {
      stopSubscription();
      subscribedIds = nextIds;
      stopSse = portalApi.subscribeStatusEvents({
        onSnapshot(snap) {
          if (portal) {
            portal.health = snap;
          }
        },
        onUpdate(update: TargetHealth) {
          if (portal) {
            portal.health[update.id] = update;
          }
        },
        onUnauthorized: redirectToLogin,
      });
    }
    if (forceRefresh) {
      pushToast({ title: "Catalog refreshed", tone: "success" });
    }
  } catch (err) {
    if (current !== generation) return;
    // 401 session errors are handled by the API client (redirect to /login);
    // authentik_credentials_required surfaces here so the user sees an ErrorState.
    error = errorMessage(err);
    errorCode = err instanceof ApiError ? err.code : null;
  } finally {
    if (current === generation) finishLoading();
  }
}

export async function bootstrapPortal(): Promise<void> {
  error = null;
  errorCode = null;
  loading = true;

  const current = ++generation;
  let user = session.user;
  if (!user) {
    try {
      user = await session.load();
    } catch (err) {
      if (current === generation) failPortalLoad(err);
      return;
    }
  }

  if (current !== generation) return;
  if (!user) {
    finishLoading();
    return;
  }

  if (session.isAdmin || session.can("apps.read")) {
    await loadPortal(false);
  } else {
    void loadSettings();
    finishLoading();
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

export function movePin(id: string, target: string): void {
  const from = pinnedIds.indexOf(id);
  const to = pinnedIds.indexOf(target);
  if (from < 0 || to < 0 || from === to) return;
  pinnedIds.splice(from, 1);
  pinnedIds.splice(to, 0, id);
  persistPrefs();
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
