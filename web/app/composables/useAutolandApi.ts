import type { KetoWidgetResponse, MeResponse, PortalResponse, TargetHealth } from '~/types/autoland'

export function extractErrorMessage(err: unknown): string {
  if (err && typeof err === 'object') {
    const rec = err as Record<string, unknown>
    const data = rec.data as Record<string, unknown> | undefined
    if (data && typeof data.message === 'string') return data.message
    if (data && typeof data.error === 'object' && data.error !== null) {
      const inner = data.error as Record<string, unknown>
      if (typeof inner.message === 'string') return inner.message
    }
    if (typeof rec.message === 'string') return rec.message
  }
  return 'An unexpected error occurred'
}

export function isUnauthorizedError(err: unknown): boolean {
  if (!err || typeof err !== 'object') return false
  const rec = err as Record<string, unknown>
  if (rec.statusCode === 401 || rec.status === 401) return true
  const response = rec.response as Record<string, unknown> | undefined
  return response?.status === 401
}

export function useAutolandApi() {
  const config = useRuntimeConfig()
  const base = config.public.apiBase

  return {
    getMe: () => $fetch<MeResponse>(`${base}/me`),
    getPortal: (refresh = false) =>
      $fetch<PortalResponse>(`${base}/portal`, {
        query: refresh ? { refresh: 'true' } : undefined
      }),
    getStatus: () => $fetch<Record<string, TargetHealth>>(`${base}/status`),
    getKetoWidget: () => $fetch<KetoWidgetResponse>(`${base}/widgets/keto`),
    logout: () =>
      $fetch<{ loggedOut: boolean; endSessionUrl?: string | null }>('/auth/logout', {
        method: 'POST'
      }),
    subscribeStatusEvents(handlers: {
      onSnapshot: (snapshot: Record<string, TargetHealth>) => void
      onUpdate: (update: TargetHealth) => void
    }): () => void {
      if (!import.meta.client) return () => {}

      let closed = false
      let es: EventSource | null = null
      let retryTimer: ReturnType<typeof setTimeout> | null = null

      const connect = () => {
        if (closed) return
        es = new EventSource(`${base}/status/events`)

        es.addEventListener('snapshot', (ev) => {
          try {
            const parsed = JSON.parse((ev as MessageEvent).data) as Record<string, TargetHealth>
            handlers.onSnapshot(parsed)
          } catch {
            // Ignore malformed SSE frames
          }
        })

        es.addEventListener('update', (ev) => {
          try {
            const parsed = JSON.parse((ev as MessageEvent).data) as TargetHealth
            handlers.onUpdate(parsed)
          } catch {
            // Ignore malformed SSE frames
          }
        })

        es.onerror = () => {
          es?.close()
          es = null
          if (!closed) {
            retryTimer = setTimeout(connect, 5000)
          }
        }
      }

      connect()

      return () => {
        closed = true
        if (retryTimer) clearTimeout(retryTimer)
        es?.close()
      }
    }
  }
}
