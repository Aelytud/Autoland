<script setup lang="ts">
import type { DensityMode, MeResponse, PortalApp, PortalResponse, TargetHealth } from '~/types/eos'
import { extractErrorMessage, isUnauthorizedError } from '~/composables/useEosApi'

const api = useEosApi()
const me = useState<MeResponse | null>('eos-me', () => null)
const portal = useState<PortalResponse | null>('eos-portal', () => null)
const paletteOpen = useState<boolean>('eos-palette-open', () => false)
const refreshing = useState<boolean>('eos-refreshing', () => false)
const triggerRefresh = useState<(() => Promise<void>) | null>('eos-refresh-fn', () => null)

const loading = ref(true)
const authRequired = ref(false)
const error = ref<string | null>(null)
const selectedGroup = ref<string>('All')
const filterQuery = ref('')

const uid = computed(() => me.value?.principal.uid ?? null)
const defaultDensity = computed<DensityMode>(() => me.value?.portal.defaultDensity ?? 'grid')
const { pinnedIds, recentIds, density, isPinned, togglePin, recordLaunch, toggleDensity } =
  usePortalPrefs(uid, defaultDensity)

let stopSse: (() => void) | null = null

async function loadPortal(forceRefresh = false) {
  if (forceRefresh) {
    refreshing.value = true
  } else {
    loading.value = true
  }
  error.value = null
  authRequired.value = false

  try {
    const [meRes, portalRes] = await Promise.all([
      api.getMe(),
      api.getPortal(forceRefresh)
    ])
    me.value = meRes
    portal.value = portalRes

    if (!stopSse && portalRes.healthEnabled) {
      stopSse = api.subscribeStatusEvents({
        onSnapshot(snap) {
          if (portal.value) {
            portal.value = { ...portal.value, health: snap }
          }
        },
        onUpdate(update: TargetHealth) {
          if (portal.value) {
            portal.value = {
              ...portal.value,
              health: { ...portal.value.health, [update.id]: update }
            }
          }
        }
      })
    }
  } catch (err) {
    if (isUnauthorizedError(err)) {
      authRequired.value = true
      me.value = null
      portal.value = null
    } else {
      error.value = extractErrorMessage(err)
    }
  } finally {
    loading.value = false
    refreshing.value = false
  }
}

onMounted(() => {
  triggerRefresh.value = () => loadPortal(true)
  loadPortal(false)
})

onBeforeUnmount(() => {
  stopSse?.()
  triggerRefresh.value = null
})

const apps = computed(() => portal.value?.apps ?? [])
const healthMap = computed(() => portal.value?.health ?? {})
const healthEnabled = computed(() => portal.value?.healthEnabled ?? false)

const pinnedApps = computed(() =>
  pinnedIds.value
    .map((id) => apps.value.find((a) => a.id === id))
    .filter((a): a is PortalApp => Boolean(a))
)

const recentApps = computed(() =>
  recentIds.value
    .map((id) => apps.value.find((a) => a.id === id))
    .filter((a): a is PortalApp => Boolean(a))
    .slice(0, 6)
)

const healthStats = computed(() => {
  let healthyCount = 0
  let probedCount = 0
  for (const app of apps.value) {
    if (app.probeDisabled || !healthEnabled.value) continue
    probedCount++
    const st = healthMap.value[app.id]?.state
    if (st === 'up' || st === 'degraded') healthyCount++
  }
  return { healthyCount, probedCount }
})

const groupTabs = computed(() => {
  const tabs: Array<{ key: string; label: string; icon?: string | null }> = [
    { key: 'All', label: 'All' }
  ]
  if (pinnedApps.value.length > 0) {
    tabs.push({ key: 'Pinned', label: 'Pinned', icon: 'i-lucide-star' })
  }
  for (const grp of portal.value?.groups ?? []) {
    tabs.push({ key: grp.name, label: grp.title, icon: grp.icon })
  }
  return tabs
})

const filteredApps = computed(() => {
  const q = filterQuery.value.trim().toLowerCase()
  return apps.value.filter((app) => {
    if (selectedGroup.value === 'Pinned' && !isPinned(app.id)) return false
    if (
      selectedGroup.value !== 'All' &&
      selectedGroup.value !== 'Pinned' &&
      app.group !== selectedGroup.value
    ) {
      return false
    }
    if (!q) return true
    return (
      app.name.toLowerCase().includes(q) ||
      app.slug.toLowerCase().includes(q) ||
      app.group.toLowerCase().includes(q) ||
      (app.description || '').toLowerCase().includes(q) ||
      (app.publisher || '').toLowerCase().includes(q) ||
      app.tags.some((t) => t.toLowerCase().includes(q))
    )
  })
})

const groupedSections = computed(() => {
  const groupMeta = new Map(
    (portal.value?.groups ?? []).map((g) => [g.name, g])
  )
  const sections = new Map<string, PortalApp[]>()
  for (const app of filteredApps.value) {
    const existing = sections.get(app.group) ?? []
    existing.push(app)
    sections.set(app.group, existing)
  }
  return Array.from(sections.entries()).map(([name, items]) => ({
    name,
    title: groupMeta.get(name)?.title || name,
    icon: groupMeta.get(name)?.icon || null,
    items
  }))
})

const gridClass = computed(() =>
  density.value === 'compact'
    ? 'grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-2.5'
    : 'grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4'
)
</script>

<template>
  <div class="space-y-8">
    <!-- Unauthenticated Sign-In Gate -->
    <div v-if="authRequired" class="max-w-md mx-auto py-20">
      <UCard class="text-center space-y-5 p-4">
        <div class="size-12 mx-auto rounded-xl bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center text-emerald-400">
          <UIcon name="i-lucide-sunrise" class="size-6" />
        </div>
        <div class="space-y-1.5">
          <h1 class="text-xl font-bold text-zinc-100">Welcome to Eos</h1>
          <p class="text-sm text-zinc-400">
            Sign in with your Authentik account to view your authorized applications.
          </p>
        </div>
        <UButton to="/auth/login" external block color="primary" size="md" icon="i-lucide-log-in">
          Sign in with Authentik
        </UButton>
      </UCard>
    </div>

    <!-- Loading Skeleton -->
    <div v-else-if="loading" class="space-y-6">
      <div class="h-16 rounded-xl bg-zinc-900/60 border border-zinc-800/80 animate-pulse" />
      <div class="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
        <UCard v-for="i in 8" :key="i" class="h-36 animate-pulse" />
      </div>
    </div>

    <!-- Authenticated Portal View -->
    <template v-else-if="me">
      <GreetingBar
        v-if="me.widgets.greetingEnabled"
        :username="me.principal.username"
        :clock-format="me.widgets.clockFormat"
        :show-stats-summary="me.widgets.showStatsSummary"
        :app-count="apps.length"
        :healthy-count="healthStats.healthyCount"
        :probed-count="healthStats.probedCount"
      />

      <UAlert
        v-if="error"
        color="error"
        variant="soft"
        icon="i-lucide-alert-circle"
        :description="error"
      />

      <KetoWidget v-if="me.widgets.keto.enabled" :meta="me.widgets.keto" />

      <!-- Pinned Favorites Section -->
      <section v-if="pinnedApps.length > 0 && selectedGroup === 'All' && !filterQuery.trim()" class="space-y-3">
        <div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-zinc-400">
          <UIcon name="i-lucide-star" class="size-3.5 text-amber-400" />
          <span>Pinned</span>
        </div>
        <div :class="gridClass">
          <AppCard
            v-for="app in pinnedApps"
            :key="`pin-${app.id}`"
            :app="app"
            :health="healthMap[app.id]"
            :health-enabled="healthEnabled"
            :pinned="true"
            :density="density"
            @toggle-pin="togglePin"
            @launch="recordLaunch"
          />
        </div>
      </section>

      <!-- Recently Launched Strip -->
      <section v-if="recentApps.length > 0 && selectedGroup === 'All' && !filterQuery.trim()" class="space-y-2.5">
        <div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-zinc-400">
          <UIcon name="i-lucide-history" class="size-3.5 text-zinc-500" />
          <span>Recent</span>
        </div>
        <div class="flex flex-wrap gap-2">
          <a
            v-for="app in recentApps"
            :key="`recent-${app.id}`"
            :href="app.launchUrl"
            :target="app.openInNewTab ? '_blank' : undefined"
            :rel="app.openInNewTab ? 'noopener noreferrer' : undefined"
            class="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-zinc-900/70 hover:bg-zinc-800/80 border border-zinc-800/90 hover:border-emerald-500/40 text-xs text-zinc-200 transition-colors"
            @click="recordLaunch(app.id)"
          >
            <UIcon
              v-if="app.iconName"
              :name="app.iconName"
              class="size-3.5 text-emerald-400"
            />
            <span>{{ app.name }}</span>
          </a>
        </div>
      </section>

      <!-- Group Filter Pills & Inline Filter -->
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex flex-wrap gap-1.5">
          <UButton
            v-for="tab in groupTabs"
            :key="tab.key"
            size="xs"
            :icon="tab.icon || undefined"
            :color="selectedGroup === tab.key ? 'primary' : 'neutral'"
            :variant="selectedGroup === tab.key ? 'solid' : 'soft'"
            @click="selectedGroup = tab.key"
          >
            {{ tab.label }}
          </UButton>
        </div>
        <UInput
          v-model="filterQuery"
          placeholder="Filter visible apps..."
          icon="i-lucide-filter"
          size="sm"
          class="w-full sm:w-64"
        />
      </div>

      <!-- Empty State -->
      <div
        v-if="filteredApps.length === 0"
        class="text-center py-16 border border-dashed border-zinc-800 rounded-xl space-y-2"
      >
        <UIcon name="i-lucide-inbox" class="size-8 mx-auto text-zinc-600" />
        <p class="text-sm text-zinc-400">
          No applications match your filter or Authentik permissions.
        </p>
      </div>

      <!-- Grouped Applications -->
      <div v-else class="space-y-8">
        <section v-for="section in groupedSections" :key="section.name" class="space-y-3">
          <div class="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-zinc-400">
            <UIcon v-if="section.icon" :name="section.icon" class="size-3.5 text-emerald-400" />
            <span>{{ section.title }}</span>
            <span class="text-zinc-600 font-mono">({{ section.items.length }})</span>
          </div>
          <div :class="gridClass">
            <AppCard
              v-for="app in section.items"
              :key="app.id"
              :app="app"
              :health="healthMap[app.id]"
              :health-enabled="healthEnabled"
              :pinned="isPinned(app.id)"
              :density="density"
              @toggle-pin="togglePin"
              @launch="recordLaunch"
            />
          </div>
        </section>
      </div>

      <CommandPalette
        v-model:open="paletteOpen"
        :apps="apps"
        :health="healthMap"
        :health-enabled="healthEnabled"
        :me="me"
        :density="density"
        @launch="recordLaunch"
        @refresh="loadPortal(true)"
        @toggle-density="toggleDensity"
      />
    </template>
  </div>
</template>
