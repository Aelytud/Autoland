<script setup lang="ts">
import type { DensityMode, MeResponse, PortalApp, PortalResponse, TargetHealth } from '~/types/autoland'
import { extractErrorMessage, isUnauthorizedError } from '~/composables/useAutolandApi'

const api = useAutolandApi()
const { pushToast } = useToast()
const { isDark } = useTheme()

const me = useState<MeResponse | null>('autoland-me', () => null)
const portal = useState<PortalResponse | null>('autoland-portal', () => null)
const selectedGroup = useState<string>('autoland-selected-group', () => 'All')
const refreshing = useState<boolean>('autoland-refreshing', () => false)
const triggerRefresh = useState<(() => Promise<void>) | null>('autoland-refresh-fn', () => null)
const themeModalOpen = useState<boolean>('autoland-theme-modal', () => false)

const loading = ref(true)
const authRequired = ref(false)
const error = ref<string | null>(null)
const filterQuery = ref('')
const selectedAppId = ref<string | null>(null)
const brokenIcons = ref<Record<string, boolean>>({})

const uid = computed(() => me.value?.principal.uid ?? null)
const defaultDensity = computed<DensityMode>(() => me.value?.portal.defaultDensity ?? 'compact')
const { pinnedIds, recentIds, density, isPinned, togglePin, recordLaunch, toggleDensity } =
  usePortalPrefs(uid, defaultDensity)

let stopSse: (() => void) | null = null

function closeSse() {
  stopSse?.()
  stopSse = null
}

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

    if (!portalRes.healthEnabled) {
      closeSse()
    } else if (!stopSse) {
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
    if (forceRefresh) {
      pushToast({ title: 'Catalog refreshed', tone: 'success' })
    }
  } catch (err) {
    if (isUnauthorizedError(err)) {
      closeSse()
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
  closeSse()
  triggerRefresh.value = null
})

watch(isDark, () => {
  brokenIcons.value = {}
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
  const groupMeta = new Map((portal.value?.groups ?? []).map((g) => [g.name, g]))
  const sections = new Map<string, PortalApp[]>()
  for (const app of filteredApps.value) {
    const existing = sections.get(app.group) ?? []
    existing.push(app)
    sections.set(app.group, existing)
  }
  return Array.from(sections.entries()).map(([name, items]) => ({
    name,
    title: groupMeta.get(name)?.title || name,
    items
  }))
})

const selectedApp = computed(() =>
  apps.value.find((a) => a.id === selectedAppId.value) ?? null
)

function healthTone(state?: TargetHealth['state']): 'success' | 'warning' | 'danger' | null {
  if (state === 'up') return 'success'
  if (state === 'degraded') return 'warning'
  if (state === 'down') return 'danger'
  return null
}

function healthText(app: PortalApp): string {
  if (!healthEnabled.value || app.probeDisabled) return 'disabled'
  const h = healthMap.value[app.id]
  if (!h || h.state === 'unknown') return 'pending'
  if (h.latencyMs !== null) return `${h.state} · ${h.latencyMs} ms`
  return h.state
}

function launchApp(app: PortalApp, forceNewTab = false) {
  recordLaunch(app.id)
  if (forceNewTab || app.openInNewTab) {
    window.open(app.launchUrl, '_blank', 'noopener,noreferrer')
  } else {
    window.location.href = app.launchUrl
  }
}

const tableColumns = [
  { key: 'name', label: 'Application', sortable: true },
  { key: 'group', label: 'Group', sortable: true, muted: true },
  { key: 'status', label: 'Health', sortable: true, sortValue: (r: PortalApp) => healthMap.value[r.id]?.state ?? 'unknown' },
  { key: 'launchUrl', label: 'Endpoint', mono: true, muted: true }
]

const headerMeta = computed(() => {
  const items: Array<{ value: string | number; label?: string; tone?: 'success' | 'warning' | 'danger' | 'info' }> = [
    { value: apps.value.length, label: 'apps' },
    { value: portal.value?.groups.length ?? 0, label: 'groups' }
  ]
  if (healthStats.value.probedCount > 0) {
    items.push({
      value: `${healthStats.value.healthyCount}/${healthStats.value.probedCount}`,
      label: 'healthy',
      tone: healthStats.value.healthyCount === healthStats.value.probedCount ? 'success' : 'warning'
    })
  }
  return items
})

const commandGroups = computed(() => {
  const appItems = apps.value.map((app) => ({
    label: app.name,
    hint: app.group,
    run: () => launchApp(app)
  }))

  const actionItems: Array<{ label: string; hint?: string; shortcut?: string; run: () => void | Promise<void> }> = [
    {
      label: 'Refresh catalog',
      hint: 'Authentik sync',
      shortcut: 'r',
      run: () => loadPortal(true)
    },
    {
      label: density.value === 'compact' ? 'Switch to Grid view' : 'Switch to Table view',
      shortcut: 'v',
      run: () => toggleDensity()
    },
    {
      label: 'Appearance & themes',
      run: () => {
        themeModalOpen.value = true
      }
    }
  ]

  if (me.value?.widgets.keto.enabled && me.value.widgets.keto.publicUrl) {
    const ketoUrl = me.value.widgets.keto.publicUrl
    actionItems.push({
      label: 'Open Keto Workspaces',
      hint: ketoUrl,
      run: () => {
        window.open(ketoUrl, '_blank', 'noopener,noreferrer')
      }
    })
  }

  return [
    { title: 'Applications', items: appItems },
    { title: 'Actions', items: actionItems }
  ]
})

function moveSelection(delta: number) {
  const list = filteredApps.value
  if (!list.length) return
  const idx = list.findIndex((a) => a.id === selectedAppId.value)
  const nextIdx = idx < 0 ? 0 : (idx + delta + list.length) % list.length
  selectedAppId.value = list[nextIdx]!.id
}

useHotkeys([
  { combo: 'j', label: 'Next application', group: 'Navigation', handler: () => moveSelection(1) },
  { combo: 'k', label: 'Previous application', group: 'Navigation', handler: () => moveSelection(-1) },
  {
    combo: 'enter',
    label: 'Open selected app',
    group: 'Actions',
    when: () => Boolean(selectedApp.value),
    handler: () => {
      if (selectedApp.value) launchApp(selectedApp.value)
    }
  },
  { combo: 'r', label: 'Refresh catalog', group: 'Actions', handler: () => loadPortal(true) },
  { combo: 'v', label: 'Toggle Table / Grid', group: 'Actions', handler: () => toggleDensity() },
  {
    combo: 'esc',
    handler: () => {
      selectedAppId.value = null
    },
    when: () => Boolean(selectedAppId.value)
  }
])
</script>

<template>
  <div class="u-main-col">
    <KLoadingBar v-if="loading || refreshing" />

    <!-- Unauthenticated Sign-In Gate -->
    <div v-if="authRequired" class="e-auth-gate">
      <KPageHeader
        title="Sign in to Autoland"
        description="Authenticate with Authentik to access your authorized applications."
      />
      <div class="u-main-body" style="padding-left: 0; padding-right: 0">
        <a href="/auth/login" class="u-btn u-btn-primary u-btn-block" style="text-decoration: none">
          Sign in with Authentik
        </a>
      </div>
    </div>

    <!-- Loading Skeleton -->
    <div v-else-if="loading" class="u-main-body">
      <KSkeleton shape="text" :lines="3" />
      <KSkeleton shape="block" height="180px" />
    </div>

    <!-- Error State -->
    <div v-else-if="error && !me" class="u-main-body">
      <KErrorState
        title="Failed to load portal"
        :description="error"
        backdrop="grain"
        @retry="loadPortal(false)"
      />
    </div>

    <!-- Authenticated Portal -->
    <template v-else-if="me">
      <KPageHeader
        :title="selectedGroup === 'All' ? me.portal.title : selectedGroup"
        :description="me.portal.subtitle"
        :meta="headerMeta"
      >
        <template #actions>
          <KButton
            variant="ghost"
            size="sm"
            :icon="density === 'compact' ? 'grid' : 'list'"
            shortcut="v"
            shortcut-label="Toggle layout"
            @click="toggleDensity"
          >
            {{ density === 'compact' ? 'Grid' : 'Table' }}
          </KButton>
          <KButton
            variant="secondary"
            size="sm"
            icon="refresh"
            :loading="refreshing"
            @click="loadPortal(true)"
          >
            Refresh
          </KButton>
          <KButton
            variant="primary"
            size="sm"
            icon="search"
            @click="openCommandMenu()"
          >
            Command
          </KButton>
        </template>
      </KPageHeader>

      <div class="u-main-body">
        <GreetingBar
          v-if="me.widgets.greetingEnabled"
          :username="me.principal.username"
          :clock-format="me.widgets.clockFormat"
          :show-stats-summary="me.widgets.showStatsSummary"
          :app-count="apps.length"
          :healthy-count="healthStats.healthyCount"
          :probed-count="healthStats.probedCount"
        />

        <KCallout v-if="error" tone="danger" word="Error">
          {{ error }}
          <template #action>
            <KButton size="sm" variant="ghost" @click="loadPortal(true)">Retry</KButton>
          </template>
        </KCallout>

        <KetoWidget v-if="me.widgets.keto.enabled" :meta="me.widgets.keto" />

        <!-- Recent strip -->
        <section v-if="recentApps.length > 0 && selectedGroup === 'All' && !filterQuery.trim()">
          <h2 class="e-group-title">Recently launched</h2>
          <div class="e-inline-list">
            <a
              v-for="app in recentApps"
              :key="`recent-${app.id}`"
              :href="app.launchUrl"
              :target="app.openInNewTab ? '_blank' : undefined"
              :rel="app.openInNewTab ? 'noopener noreferrer' : undefined"
              class="e-chip-link"
              @click="recordLaunch(app.id)"
            >
              <span>{{ app.name }}</span>
              <KIcon name="external" />
            </a>
          </div>
        </section>

        <!-- Toolbar -->
        <div class="u-toolbar">
          <KInput
            v-model="filterQuery"
            icon="search"
            placeholder="Filter applications"
            hotkey="/"
          />
          <span class="u-spacer" />
          <span class="u-muted u-num" style="font-size: 13px">
            {{ filteredApps.length }} shown
          </span>
        </div>

        <KEmptyState
          v-if="filteredApps.length === 0"
          title="No applications"
          description="No applications match the active filter or your Authentik permissions."
          backdrop="contours"
        >
          <template v-if="filterQuery || selectedGroup !== 'All'" #action>
            <KButton
              size="sm"
              @click="filterQuery = ''; selectedGroup = 'All'"
            >
              Reset filter
            </KButton>
          </template>
        </KEmptyState>

        <!-- Table View (Kronos default) -->
        <KTable
          v-else-if="density === 'compact'"
          :columns="tableColumns"
          :rows="filteredApps"
          :selected-id="selectedAppId"
          :dense="true"
          @select="(row: PortalApp) => { selectedAppId = row.id }"
        >
          <template #cell-name="{ row }">
            <div style="display: flex; align-items: center; gap: 8px">
              <span class="e-app-glyph">
                <img
                  v-if="row.iconUrl && !brokenIcons[row.id]"
                  :src="`${row.iconUrl}?theme=${isDark ? 'dark' : 'light'}`"
                  :alt="row.name"
                  loading="lazy"
                  @error="brokenIcons = { ...brokenIcons, [row.id]: true }"
                >
                <KIcon v-else name="globe" />
              </span>
              <a
                :href="row.launchUrl"
                :target="row.openInNewTab ? '_blank' : undefined"
                :rel="row.openInNewTab ? 'noopener noreferrer' : undefined"
                style="font-weight: 500; text-decoration: none"
                @click.stop="recordLaunch(row.id)"
              >
                {{ row.name }}
              </a>
              <span v-if="row.badge" class="u-muted" style="font-size: 13px">
                [{{ row.badge }}]
              </span>
            </div>
          </template>

          <template #cell-status="{ row }">
            <KStatus
              v-if="healthEnabled && !row.probeDisabled"
              :tone="healthTone(healthMap[row.id]?.state)"
            >
              {{ healthText(row) }}
            </KStatus>
            <span v-else class="u-muted">—</span>
          </template>

          <template #actions="{ row }">
            <div style="display: inline-flex; gap: 4px">
              <KButton
                variant="ghost"
                size="sm"
                icon="star"
                :title="isPinned(row.id) ? 'Unpin' : 'Pin'"
                @click="togglePin(row.id)"
              />
              <KButton
                variant="ghost"
                size="sm"
                icon="external"
                title="Open"
                @click="launchApp(row, true)"
              />
            </div>
          </template>
        </KTable>

        <!-- Grid View (tone-stepped Kronos cards) -->
        <div v-else style="display: flex; flex-direction: column; gap: var(--space-6)">
          <section v-if="pinnedApps.length > 0 && selectedGroup === 'All' && !filterQuery.trim()">
            <h2 class="e-group-title">Pinned</h2>
            <div class="e-app-grid">
              <AppCard
                v-for="app in pinnedApps"
                :key="`pin-${app.id}`"
                :app="app"
                :health="healthMap[app.id]"
                :health-enabled="healthEnabled"
                :pinned="true"
                :selected="selectedAppId === app.id"
                @select="(a) => { selectedAppId = a.id }"
                @toggle-pin="togglePin"
                @launch="recordLaunch"
              />
            </div>
          </section>

          <section v-for="section in groupedSections" :key="section.name">
            <h2 class="e-group-title">{{ section.title }}</h2>
            <div class="e-app-grid">
              <AppCard
                v-for="app in section.items"
                :key="app.id"
                :app="app"
                :health="healthMap[app.id]"
                :health-enabled="healthEnabled"
                :pinned="isPinned(app.id)"
                :selected="selectedAppId === app.id"
                @select="(a) => { selectedAppId = a.id }"
                @toggle-pin="togglePin"
                @launch="recordLaunch"
              />
            </div>
          </section>
        </div>
      </div>

      <KCommandMenu
        :groups="commandGroups"
        placeholder="Jump to application, group or action"
      />
    </template>
  </div>

  <KInspector
    v-if="selectedApp"
    :title="selectedApp.name"
    :subtitle="selectedApp.group"
  >
    <template #status>
      <KStatus
        v-if="healthEnabled && !selectedApp.probeDisabled"
        :tone="healthTone(healthMap[selectedApp.id]?.state)"
      >
        {{ healthText(selectedApp) }}
      </KStatus>
    </template>
    <template #actions>
      <KButton variant="primary" size="sm" icon="external" @click="launchApp(selectedApp, true)">
        Launch
      </KButton>
      <KButton variant="secondary" size="sm" icon="star" @click="togglePin(selectedApp.id)">
        {{ isPinned(selectedApp.id) ? 'Unpin' : 'Pin' }}
      </KButton>
      <KButton variant="ghost" size="sm" icon="x" @click="selectedAppId = null" />
    </template>

    <div class="u-inspector-sec">
      <div class="u-kv">
        <dt>Slug</dt>
        <dd class="is-mono">{{ selectedApp.slug }}</dd>
        <dt>Source</dt>
        <dd>{{ selectedApp.source }}</dd>
        <dt>URL</dt>
        <dd><KCopyValue :value="selectedApp.launchUrl" mono /></dd>
        <template v-if="selectedApp.publisher">
          <dt>Publisher</dt>
          <dd>{{ selectedApp.publisher }}</dd>
        </template>
        <template v-if="selectedApp.tags.length">
          <dt>Tags</dt>
          <dd class="is-mono">{{ selectedApp.tags.join(', ') }}</dd>
        </template>
        <template v-if="healthMap[selectedApp.id]?.httpStatus">
          <dt>HTTP status</dt>
          <dd class="is-mono">{{ healthMap[selectedApp.id]?.httpStatus }}</dd>
        </template>
        <template v-if="healthMap[selectedApp.id]?.message">
          <dt>Probe note</dt>
          <dd>{{ healthMap[selectedApp.id]?.message }}</dd>
        </template>
      </div>
    </div>

    <div v-if="selectedApp.description" class="u-inspector-sec">
      <div class="u-inspector-sec-title">Description</div>
      <p style="margin: 0; font-size: 13px; color: var(--ink-muted)">
        {{ selectedApp.description }}
      </p>
    </div>
  </KInspector>
</template>
