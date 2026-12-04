<script setup lang="ts">
import type { DensityMode, MeResponse, PortalResponse } from '~/types/autoland'

const api = useAutolandApi()
const { pushToast } = useToast()
const { cycleTheme, isDark } = useTheme()

const me = useState<MeResponse | null>('autoland-me', () => null)
const portal = useState<PortalResponse | null>('autoland-portal', () => null)
const selectedGroup = useState<string>('autoland-selected-group', () => 'All')
const refreshing = useState<boolean>('autoland-refreshing', () => false)
const triggerRefresh = useState<(() => Promise<void>) | null>('autoland-refresh-fn', () => null)
const themeModalOpen = useState<boolean>('autoland-theme-modal', () => false)

const uid = computed(() => me.value?.principal.uid ?? null)
const defaultDensity = computed<DensityMode>(() => me.value?.portal.defaultDensity ?? 'compact')
const { pinnedIds, density, toggleDensity } = usePortalPrefs(uid, defaultDensity)

const nowClock = ref('')
let clockTimer: ReturnType<typeof setInterval> | null = null

function updateClock() {
  const fmt = me.value?.widgets.clockFormat === '12h'
  nowClock.value = new Intl.DateTimeFormat(undefined, {
    hour: '2-digit',
    minute: '2-digit',
    hour12: fmt
  }).format(new Date())
}

onMounted(() => {
  updateClock()
  clockTimer = setInterval(updateClock, 15000)
})

onBeforeUnmount(() => {
  if (clockTimer) clearInterval(clockTimer)
})

const healthSummary = computed(() => {
  const apps = portal.value?.apps ?? []
  const healthMap = portal.value?.health ?? {}
  if (!portal.value?.healthEnabled || apps.length === 0) return null
  let up = 0
  let down = 0
  let total = 0
  for (const app of apps) {
    if (app.probeDisabled) continue
    total++
    const st = healthMap[app.id]?.state
    if (st === 'up' || st === 'degraded') up++
    else if (st === 'down') down++
  }
  return { up, down, total }
})

const railItems = computed(() => [
  { id: 'portal', icon: 'home', label: 'Applications', active: selectedGroup.value !== 'Pinned' },
  { id: 'pinned', icon: 'star', label: 'Pinned', active: selectedGroup.value === 'Pinned' }
])

const statusLeft = computed(() => {
  const segs: Array<{ text: string; active?: boolean }> = [
    { text: '1:portal', active: true }
  ]
  if (me.value?.widgets.keto.enabled) {
    segs.push({ text: '2:keto' })
  }
  return segs
})

const statusRight = computed(() => {
  const segs: Array<{ text: string; tone?: 'success' | 'warning' | 'danger' | 'info' }> = []
  if (healthSummary.value && healthSummary.value.total > 0) {
    segs.push({
      text: `${healthSummary.value.up}/${healthSummary.value.total} up`,
      tone: healthSummary.value.down > 0 ? 'danger' : 'success'
    })
  }
  segs.push({ text: isDark.value ? 'dark' : 'light' })
  if (nowClock.value) {
    segs.push({ text: nowClock.value })
  }
  return segs
})

useHotkeys([
  {
    combo: 't',
    label: 'Cycle theme',
    group: 'General',
    handler: () => {
      const next = cycleTheme()
      pushToast({ title: `Theme: ${next.name}`, detail: next.note })
    }
  }
])

async function handleLogout() {
  try {
    const res = await api.logout()
    window.location.href = res.endSessionUrl || '/auth/login'
  } catch {
    window.location.href = '/auth/login'
  }
}
</script>

<template>
  <div class="u-app">
    <aside class="u-rail" aria-label="Primary rail">
      <NuxtLink to="/" class="u-rail-logo" title="Autoland" style="text-decoration: none">
        <KIcon name="globe" class-name="u-logo" />
      </NuxtLink>
      <div class="u-rail-items">
        <button
          v-for="item in railItems"
          :key="item.id"
          type="button"
          :class="['u-rail-item', item.active && 'is-active']"
          :title="item.label"
          :aria-label="item.label"
          @click="selectedGroup = item.id === 'pinned' ? 'Pinned' : 'All'"
        >
          <KIcon :name="item.icon" />
        </button>
      </div>
      <div class="u-rail-foot">
        <button
          type="button"
          class="u-rail-item"
          title="Appearance"
          aria-label="Appearance"
          @click="themeModalOpen = true"
        >
          <KIcon name="settings" />
        </button>
      </div>
    </aside>

    <aside class="u-sidebar" aria-label="Portal navigation">
      <div class="u-sidebar-head">
        <button type="button" class="u-switcher" @click="openCommandMenu()">
          <span class="u-switcher-title">{{ me?.portal.title || 'Autoland' }}</span>
          <span class="u-switcher-sub">{{ me?.portal.subtitle || 'Application Portal' }}</span>
        </button>
      </div>

      <div class="u-sidebar-body">
        <div class="u-nav-group">
          <div class="u-nav-title">Views</div>
          <button
            type="button"
            :class="['u-nav-item', selectedGroup === 'All' && 'is-active']"
            @click="selectedGroup = 'All'"
          >
            <span class="u-nav-label">All applications</span>
            <span class="u-nav-count">{{ portal?.apps.length ?? 0 }}</span>
          </button>
          <button
            v-if="pinnedIds.length > 0"
            type="button"
            :class="['u-nav-item', selectedGroup === 'Pinned' && 'is-active']"
            @click="selectedGroup = 'Pinned'"
          >
            <span class="u-nav-label">Pinned</span>
            <span class="u-nav-count">{{ pinnedIds.length }}</span>
          </button>
        </div>

        <div v-if="(portal?.groups.length ?? 0) > 0" class="u-nav-group">
          <div class="u-nav-title">Groups</div>
          <button
            v-for="grp in portal?.groups ?? []"
            :key="grp.name"
            type="button"
            :class="['u-nav-item', selectedGroup === grp.name && 'is-active']"
            @click="selectedGroup = grp.name"
          >
            <span class="u-nav-label">{{ grp.title }}</span>
          </button>
        </div>

        <div v-if="me" class="u-nav-group">
          <div class="u-nav-title">Layout</div>
          <button type="button" class="u-nav-item" @click="toggleDensity">
            <span class="u-nav-label">
              {{ density === 'compact' ? 'Table view' : 'Grid view' }}
            </span>
          </button>
          <button
            type="button"
            class="u-nav-item"
            :disabled="refreshing"
            @click="triggerRefresh?.()"
          >
            <span class="u-nav-label">{{ refreshing ? 'Refreshing…' : 'Refresh catalog' }}</span>
          </button>
        </div>
      </div>

      <div class="u-sidebar-foot">
        <div v-if="me" class="u-user">
          <div class="u-user-main">
            <div class="u-user-name">{{ me.principal.username }}</div>
            <div class="u-user-sub">{{ me.principal.email || me.authMode }}</div>
          </div>
          <div style="display: flex; gap: 4px">
            <KButton
              variant="ghost"
              size="sm"
              icon="settings"
              title="Themes"
              @click="themeModalOpen = true"
            />
            <KButton
              v-if="me.authMode === 'oidc'"
              variant="ghost"
              size="sm"
              icon="logout"
              title="Sign out"
              @click="handleLogout"
            />
          </div>
        </div>
      </div>
    </aside>

    <main class="u-main">
      <slot />
    </main>

    <KStatusLine
      session="autoland"
      :left="statusLeft"
      :right="statusRight"
    />
  </div>

  <KDialog :open="themeModalOpen" title="Appearance" description="Select a Kronos color theme." wide @close="themeModalOpen = false">
    <div class="e-theme-popover">
      <KThemePicker />
      <div v-if="me?.portal.authentikUserSettingsUrl || me?.portal.authentikAdminUrl" style="display: flex; gap: 8px; flex-wrap: wrap">
        <a
          v-if="me?.portal.authentikUserSettingsUrl"
          :href="me.portal.authentikUserSettingsUrl"
          target="_blank"
          rel="noopener noreferrer"
          class="u-btn u-btn-secondary u-btn-sm"
          style="text-decoration: none"
        >
          Authentik user settings
        </a>
        <a
          v-if="me?.portal.authentikAdminUrl"
          :href="me.portal.authentikAdminUrl"
          target="_blank"
          rel="noopener noreferrer"
          class="u-btn u-btn-secondary u-btn-sm"
          style="text-decoration: none"
        >
          Authentik admin console
        </a>
      </div>
    </div>
    <template #footer>
      <KButton variant="ghost" @click="themeModalOpen = false">Close</KButton>
    </template>
  </KDialog>
</template>
