import type {
  KetoWidgetResponse,
  MeResponse,
  PortalResponse,
  TargetHealth
} from '../types/autoland.js';

const API_BASE = '/api/v1';

export class AutolandApiError extends Error {
  readonly status: number;
  readonly code?: string;

  constructor(status: number, message: string, code?: string) {
    super(message);
    this.name = 'AutolandApiError';
    this.status = status;
    this.code = code;
  }
}

export function extractErrorMessage(err: unknown): string {
  if (err instanceof AutolandApiError) {
    return err.message;
  }
  if (err instanceof Error && err.message) {
    return err.message;
  }
  if (err && typeof err === 'object') {
    const rec = err as Record<string, unknown>;
    if (typeof rec.message === 'string') return rec.message;
  }
  return 'An unexpected error occurred';
}

export function isUnauthorizedError(err: unknown): boolean {
  if (err instanceof AutolandApiError) {
    return err.status === 401;
  }
  if (!err || typeof err !== 'object') return false;
  const rec = err as Record<string, unknown>;
  return rec.statusCode === 401 || rec.status === 401;
}

async function request<T>(path: string, init: RequestInit = {}): Promise<T> {
  const headers = new Headers(init.headers);
  if (init.body !== undefined && !headers.has('Content-Type')) {
    headers.set('Content-Type', 'application/json');
  }

  const response = await fetch(path, {
    credentials: 'same-origin',
    ...init,
    headers
  });

  if (!response.ok) {
    let message = `${response.status} ${response.statusText}`.trim();
    let code: string | undefined;
    try {
      const payload = (await response.json()) as {
        message?: string;
        error?: string | { message?: string };
      };
      if (typeof payload.message === 'string' && payload.message.length > 0) {
        message = payload.message;
      } else if (
        payload.error &&
        typeof payload.error === 'object' &&
        typeof payload.error.message === 'string'
      ) {
        message = payload.error.message;
      }
      if (typeof payload.error === 'string') {
        code = payload.error;
      }
    } catch {
      // ignore non-JSON error bodies
    }
    throw new AutolandApiError(response.status, message, code);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  const text = await response.text();
  if (!text) {
    return undefined as T;
  }
  return JSON.parse(text) as T;
}

export const autolandApi = {
  getMe: () => request<MeResponse>(`${API_BASE}/me`),
  getPortal: (refresh = false) =>
    request<PortalResponse>(`${API_BASE}/portal${refresh ? '?refresh=true' : ''}`),
  getStatus: () => request<Record<string, TargetHealth>>(`${API_BASE}/status`),
  getKetoWidget: () => request<KetoWidgetResponse>(`${API_BASE}/widgets/keto`),
  logout: () =>
    request<{ loggedOut: boolean; endSessionUrl?: string | null }>('/auth/logout', {
      method: 'POST'
    }),
  subscribeStatusEvents(handlers: {
    onSnapshot: (snapshot: Record<string, TargetHealth>) => void;
    onUpdate: (update: TargetHealth) => void;
  }): () => void {
    if (typeof window === 'undefined') return () => {};

    let closed = false;
    let es: EventSource | null = null;
    let retryTimer: ReturnType<typeof setTimeout> | null = null;

    const connect = () => {
      if (closed) return;
      es = new EventSource(`${API_BASE}/status/events`);

      es.addEventListener('snapshot', (ev) => {
        try {
          const parsed = JSON.parse((ev as MessageEvent).data) as Record<string, TargetHealth>;
          handlers.onSnapshot(parsed);
        } catch {
          // ignore malformed SSE frames
        }
      });

      es.addEventListener('update', (ev) => {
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
  }
};
