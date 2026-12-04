import type { DensityMode } from '~/types/autoland'

interface StoredPortalPrefs {
  pinnedIds: string[]
  recentIds: string[]
  density?: DensityMode
}

const MAX_RECENTS = 8

export function usePortalPrefs(uid: Ref<string | null>, defaultDensity: Ref<DensityMode>) {
  const pinnedIds = useState<string[]>('autoland-prefs-pinned', () => [])
  const recentIds = useState<string[]>('autoland-prefs-recents', () => [])
  const density = useState<DensityMode>('autoland-prefs-density', () => defaultDensity.value)

  function storageKey(currentUid: string | null): string {
    return `autoland:portal:prefs:${currentUid || 'anon'}`
  }

  function load(currentUid: string | null) {
    if (!import.meta.client) return
    try {
      const raw = localStorage.getItem(storageKey(currentUid))
      if (!raw) {
        pinnedIds.value = []
        recentIds.value = []
        density.value = defaultDensity.value
        return
      }
      const parsed = JSON.parse(raw) as Partial<StoredPortalPrefs>
      pinnedIds.value = Array.isArray(parsed.pinnedIds)
        ? parsed.pinnedIds.filter((s): s is string => typeof s === 'string')
        : []
      recentIds.value = Array.isArray(parsed.recentIds)
        ? parsed.recentIds.filter((s): s is string => typeof s === 'string').slice(0, MAX_RECENTS)
        : []
      density.value =
        parsed.density === 'compact' || parsed.density === 'grid'
          ? parsed.density
          : defaultDensity.value
    } catch {
      pinnedIds.value = []
      recentIds.value = []
      density.value = defaultDensity.value
    }
  }

  function persist() {
    if (!import.meta.client) return
    try {
      const payload: StoredPortalPrefs = {
        pinnedIds: pinnedIds.value,
        recentIds: recentIds.value,
        density: density.value
      }
      localStorage.setItem(storageKey(uid.value), JSON.stringify(payload))
    } catch {
      // Ignore storage quota errors
    }
  }

  watch(
    uid,
    (nextUid) => {
      load(nextUid)
    },
    { immediate: true }
  )

  function isPinned(id: string): boolean {
    return pinnedIds.value.includes(id)
  }

  function togglePin(id: string) {
    if (isPinned(id)) {
      pinnedIds.value = pinnedIds.value.filter((item) => item !== id)
    } else {
      pinnedIds.value = [...pinnedIds.value, id]
    }
    persist()
  }

  function recordLaunch(id: string) {
    recentIds.value = [id, ...recentIds.value.filter((item) => item !== id)].slice(0, MAX_RECENTS)
    persist()
  }

  function setDensity(next: DensityMode) {
    density.value = next
    persist()
  }

  function toggleDensity() {
    setDensity(density.value === 'grid' ? 'compact' : 'grid')
  }

  return {
    pinnedIds,
    recentIds,
    density,
    isPinned,
    togglePin,
    recordLaunch,
    setDensity,
    toggleDensity
  }
}
