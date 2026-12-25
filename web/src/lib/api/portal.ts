import { api } from "./client.js";
import type { Place } from "../types/portal.js";
import type {
  Cluster,
  Feed,
  GuideEntry,
  GuidesResponse,
  KetoWidgetResponse,
  PortalResponse,
  SettingsResponse,
  TargetHealth,
  UpsertGuideRequest,
  Weather,
} from "../types/portal.js";

const INITIAL_RETRY_MS = 3000;
const MAX_RETRY_MS = 30_000;
const MAX_RATE_LIMIT_RETRIES = 5;

function parseRetryAfterMs(header: string | null): number {
  const secs = header ? Number.parseInt(header, 10) : Number.NaN;
  if (Number.isFinite(secs) && secs > 0) {
    return Math.max(5000, secs * 1000);
  }
  return 10_000;
}

function dispatchSseFrame(
  rawFrame: string,
  handlers: {
    onSnapshot: (snapshot: Record<string, TargetHealth>) => void;
    onUpdate: (update: TargetHealth) => void;
  },
): void {
  let eventName = "message";
  const dataLines: string[] = [];

  for (const line of rawFrame.split("\n")) {
    if (!line || line.startsWith(":")) continue;
    const colon = line.indexOf(":");
    const field = colon === -1 ? line : line.slice(0, colon);
    let value = colon === -1 ? "" : line.slice(colon + 1);
    if (value.startsWith(" ")) value = value.slice(1);
    if (field === "event") eventName = value;
    else if (field === "data") dataLines.push(value);
  }

  if (dataLines.length === 0) return;
  const payload = dataLines.join("\n");

  try {
    if (eventName === "snapshot") {
      const parsed = JSON.parse(payload) as Record<string, TargetHealth>;
      handlers.onSnapshot(parsed);
    } else if (eventName === "update") {
      const parsed = JSON.parse(payload) as TargetHealth;
      handlers.onUpdate(parsed);
    }
  } catch {
    // ignore malformed SSE frames
  }
}

export const portalApi = {
  getSettings: () => api.get<SettingsResponse>("/settings"),
  getPortal: (refresh = false) =>
    api.get<PortalResponse>("/portal", {
      query: { refresh: refresh || undefined },
    }),
  getKetoWidget: () => api.get<KetoWidgetResponse>("/widgets/keto"),
  getHome: () => api.get<{ home: unknown }>("/home"),
  saveHome: (home: unknown) => api.put<void>("/home", home),
  /** Keeps a picture of the person's own; answers with its id. */
  async addPicture(picture: Blob): Promise<string> {
    const res = await fetch(api.url("/home/pictures"), {
      method: "POST",
      credentials: "same-origin",
      headers: { "Content-Type": picture.type },
      body: picture,
    });
    if (!res.ok) {
      const problem = (await res.json().catch(() => null)) as { detail?: string } | null;
      throw new Error(problem?.detail ?? "The picture could not be saved");
    }
    return ((await res.json()) as { id: string }).id;
  },
  getPlaces: (q: string) => api.get<Place[]>("/widgets/places", { query: { q } }),
  getWeather: (lat: number, lon: number) =>
    api.get<Weather>("/widgets/weather", { query: { lat, lon } }),
  getFeed: (url: string) =>
    api.get<Feed>("/widgets/feed", { query: { url } }),
  getCluster: () => api.get<Cluster>("/widgets/cluster"),
  getGuides: (all = false) =>
    api.get<GuidesResponse>("/guides", { query: { all: all || undefined } }),
  createGuide: (body: UpsertGuideRequest) =>
    api.post<GuideEntry>("/guides", body),
  updateGuide: (id: string, body: UpsertGuideRequest) =>
    api.patch<GuideEntry>(`/guides/${encodeURIComponent(id)}`, body),
  deleteGuide: (id: string) =>
    api.delete<void>(`/guides/${encodeURIComponent(id)}`),
  subscribeStatusEvents(handlers: {
    onSnapshot: (snapshot: Record<string, TargetHealth>) => void;
    onUpdate: (update: TargetHealth) => void;
    onUnauthorized?: () => void;
  }): () => void {
    if (typeof window === "undefined") return () => {};

    let closed = false;
    let controller: AbortController | null = null;
    let retryTimer: ReturnType<typeof setTimeout> | null = null;
    let attempt = 0;
    let rateLimitRetries = 0;

    const scheduleReconnect = (delayMs?: number) => {
      if (closed) return;
      const waitMs =
        delayMs ??
        Math.min(MAX_RETRY_MS, INITIAL_RETRY_MS * 2 ** Math.min(attempt, 4));
      attempt += 1;
      retryTimer = setTimeout(() => {
        retryTimer = null;
        void connect();
      }, waitMs);
    };

    const connect = async () => {
      if (closed) return;
      controller = new AbortController();

      try {
        const res = await fetch(api.url("/status/events"), {
          credentials: "same-origin",
          headers: { Accept: "text/event-stream" },
          signal: controller.signal,
        });

        if (closed) return;

        if (res.status === 401) {
          let code: string | undefined;
          try {
            const body = (await res.json()) as { code?: unknown };
            if (typeof body.code === "string") code = body.code;
          } catch {
            // ignore non-JSON body
          }
          closed = true;
          if (code !== "authentik_credentials_required") {
            handlers.onUnauthorized?.();
          }
          return;
        }

        if (res.status === 403 || res.status === 503) {
          closed = true;
          return;
        }

        if (res.status === 429) {
          rateLimitRetries += 1;
          if (rateLimitRetries >= MAX_RATE_LIMIT_RETRIES) {
            closed = true;
            return;
          }
          const retryAfterMs = parseRetryAfterMs(
            res.headers.get("retry-after"),
          );
          const backoffMs = Math.min(
            MAX_RETRY_MS,
            INITIAL_RETRY_MS * 2 ** Math.min(attempt, 4),
          );
          scheduleReconnect(Math.max(retryAfterMs, backoffMs));
          return;
        }

        if (!res.ok || !res.body) {
          scheduleReconnect();
          return;
        }

        attempt = 0;
        rateLimitRetries = 0;

        const reader = res.body.getReader();
        const decoder = new TextDecoder();
        let buffer = "";

        while (!closed) {
          const { done, value } = await reader.read();
          if (done) break;
          buffer += decoder.decode(value, { stream: true }).replace(/\r\n/g, "\n");

          let sep = buffer.indexOf("\n\n");
          while (sep !== -1) {
            const frame = buffer.slice(0, sep);
            buffer = buffer.slice(sep + 2);
            if (frame.trim()) {
              dispatchSseFrame(frame, handlers);
            }
            sep = buffer.indexOf("\n\n");
          }
        }

        if (!closed) {
          scheduleReconnect();
        }
      } catch (err) {
        if (closed || (err instanceof DOMException && err.name === "AbortError")) {
          return;
        }
        scheduleReconnect();
      }
    };

    void connect();

    return () => {
      closed = true;
      if (retryTimer) {
        clearTimeout(retryTimer);
        retryTimer = null;
      }
      controller?.abort();
      controller = null;
    };
  },
};
