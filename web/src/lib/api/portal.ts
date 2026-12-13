import { isMockData } from "@aelytud/kronos-ui";
import { api } from "./client.js";
import type {
  KetoWidgetResponse,
  PortalResponse,
  SettingsResponse,
  TargetHealth,
} from "../types/portal.js";

export const portalApi = {
  getSettings: () => api.get<SettingsResponse>("/settings"),
  getPortal: (refresh = false) =>
    api.get<PortalResponse>("/portal", {
      query: { refresh: refresh || undefined },
    }),
  getStatus: () => api.get<Record<string, TargetHealth>>("/status"),
  getKetoWidget: () => api.get<KetoWidgetResponse>("/widgets/keto"),
  subscribeStatusEvents(handlers: {
    onSnapshot: (snapshot: Record<string, TargetHealth>) => void;
    onUpdate: (update: TargetHealth) => void;
  }): () => void {
    // TEMPORARY: mock data has no event stream; the snapshot from /portal is enough.
    if (typeof window === "undefined" || isMockData()) return () => {};

    let closed = false;
    let es: EventSource | null = null;
    let retryTimer: ReturnType<typeof setTimeout> | null = null;

    const connect = () => {
      if (closed) return;
      es = new EventSource(api.url("/status/events"));

      es.addEventListener("snapshot", (ev) => {
        try {
          const parsed = JSON.parse((ev as MessageEvent).data) as Record<
            string,
            TargetHealth
          >;
          handlers.onSnapshot(parsed);
        } catch {
          // ignore malformed SSE frames
        }
      });

      es.addEventListener("update", (ev) => {
        try {
          const parsed = JSON.parse((ev as MessageEvent).data) as TargetHealth;
          handlers.onUpdate(parsed);
        } catch {
          // ignore malformed SSE frames
        }
      });

      es.onerror = () => {
        es?.close();
        es = null;
        if (!closed) {
          retryTimer = setTimeout(connect, 5000);
        }
      };
    };

    connect();

    return () => {
      closed = true;
      if (retryTimer) clearTimeout(retryTimer);
      es?.close();
    };
  },
};
