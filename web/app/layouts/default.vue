<script setup lang="ts">
import type { DensityMode, MeResponse, PortalResponse } from '~/types/eos'

const api = useEosApi()
const me = useState<MeResponse | null>('eos-me', () => null)
const portal = useState<PortalResponse | null>('eos-portal', () => null)
const paletteOpen = useState<boolean>('eos-palette-open', () => false)
const refreshing = useState<boolean>('eos-refreshing', () => false)
const triggerRefresh = useState<(() => Promise<void>) | null>('eos-refresh-fn', () => null)

const uid = computed(() => me.value?.principal.uid ?? null)
const defaultDensity = computed<DensityMode>(() => me.value?.portal.defaultDensity ?? 'grid')
const { density, toggleDensity } = usePortalPrefs(uid, defaultDensity)

const healthSummary = computed(() => {
  const apps = portal.value?.apps ?? []
  const healthMap = portal.value?.health ?? {}
  if (!portal.value?.healthEnabled || apps.length === 0) return null

  let up = 0
  let total = 0
  for (const app of apps) {
    if (app.probeDisabled) continue
    total++
    const st = healthMap[app.id]?.state
    if (st === 'up' || st === 'degraded') up++
  }
  if (total === 0) return null
  return { up, total, allUp: up === total }
})

const initials = computed(() => {
  const name = me.value?.principal.username || 'U'
  return name.slice(0, 2).toUpperCase()
})

async function handleRefresh() {
  if (triggerRefresh.value) {
    await triggerRefresh.value()
  }
}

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
  <div class="min-h-screen flex flex-col bg-zinc-950 text-zinc-100">
    <!-- Kronos Topbar + Search-Focus Header -->
    <header class="sticky top-0 z-30 h-16 border-b border-zinc-800/80 bg-zinc-950/85 backdrop-blur-md">
      <div class="max-w-7xl mx-auto h-full px-4 sm:px-6 flex items-center justify-between gap-3">
        <!-- Brand -->
        <NuxtLink to="/" class="flex items-center gap-3 shrink-0 group">
          <div class="size-9 rounded-lg bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center text-emerald-400 transition-colors group-hover:bg-emerald-500/20">
            <UIcon name="i-lucide-sunrise" class="size-5" />
          </div>
          <div class="hidden sm:block">
            <div class="font-semibold tracking-tight text-sm text-zinc-100 leading-tight">
              {{ me?.portal.title || 'Eos' }}
            </div>
            <div class="text-[11px] text-zinc-400 leading-tight">
              {{ me?.portal.subtitle || 'Application Portal' }}
            </div>
          </div>
        </NuxtLink>

        <!-- Search Trigger (Cmd+K) -->
        <button
          v-if="me"
          type="button"
          class="flex-1 max-w-md h-9 px-3 rounded-lg bg-zinc-900/90 border border-zinc-800 hover:border-zinc-700 text-zinc-400 hover:text-zinc-200 flex items-center justify-between gap-2 text-sm transition-colors cursor-pointer"
          @click="paletteOpen = true"
        >
          <span class="flex items-center gap-2 truncate">
            <UIcon name="i-lucide-search" class="size-4 text-zinc-500 shrink-0" />
            <span class="truncate">Search apps, groups, tags...</span>
          </span>
          <span class="hidden sm:flex items-center gap-1 shrink-0">
            <UKbd size="sm">⌘K</UKbd>
          </span>
        </button>
        <div v-else class="flex-1" />

        <!-- Right Controls -->
        <div class="flex items-center gap-2 shrink-0">
          <UBadge
            v-if="healthSummary"
            :color="healthSummary.allUp ? 'success' : 'warning'"
            variant="soft"
            size="sm"
            class="hidden md:inline-flex items-center gap-1.5"
          >
            <span
              class="size-1.5 rounded-full"
              :class="healthSummary.allUp ? 'bg-emerald-400' : 'bg-amber-400'"
            />
            {{ healthSummary.up }}/{{ healthSummary.total }} online
          </UBadge>

          <UTooltip v-if="me" :text="density === 'grid' ? 'Switch to Compact view' : 'Switch to Grid view'">
            <UButton
              color="neutral"
              variant="ghost"
              size="sm"
              :icon="density === 'grid' ? 'i-lucide-list' : 'i-lucide-layout-grid'"
              aria-label="Toggle layout density"
              @click="toggleDensity"
            />
          </UTooltip>

          <UTooltip v-if="me" text="Refresh catalog from Authentik">
            <UButton
              color="neutral"
              variant="ghost"
              size="sm"
              icon="i-lucide-refresh-cw"
              :loading="refreshing"
              aria-label="Refresh applications"
              @click="handleRefresh"
            />
          </UTooltip>

          <!-- User Profile Popover -->
          <UPopover v-if="me" :content="{ align: 'end', sideOffset: 8 }">
            <button
              type="button"
              class="flex items-center gap-2 pl-1.5 pr-2.5 py-1 rounded-lg border border-zinc-800/90 bg-zinc-900/70 hover:bg-zinc-800/80 transition-colors cursor-pointer"
            >
              <span class="size-6 rounded-md bg-emerald-500/20 border border-emerald-500/30 text-emerald-300 text-xs font-semibold flex items-center justify-center">
                {{ initials }}
              </span>
              <span class="hidden sm:inline text-xs font-medium text-zinc-200 max-w-28 truncate">
                {{ me.principal.username }}
              </span>
              <UIcon name="i-lucide-chevron-down" class="size-3.5 text-zinc-500" />
            </button>

            <template #content>
              <div class="w-72 p-4 bg-zinc-900 border border-zinc-800 rounded-xl shadow-xl space-y-3">
                <div class="space-y-1">
                  <div class="flex items-center justify-between gap-2">
                    <span class="text-sm font-semibold text-zinc-100 truncate">
                      {{ me.principal.username }}
                    </span>
                    <UBadge v-if="me.principal.isAdmin" color="primary" variant="soft" size="xs">
                      Admin
                    </UBadge>
                  </div>
                  <p v-if="me.principal.email" class="text-xs text-zinc-400 truncate">
                    {{ me.principal.email }}
                  </p>
                </div>

                <div v-if="me.principal.groups.length" class="flex flex-wrap gap-1 pt-1 border-t border-zinc-800/80">
                  <UBadge
                    v-for="group in me.principal.groups"
                    :key="group"
                    color="neutral"
                    variant="subtle"
                    size="xs"
                  >
                    {{ group }}
                  </UBadge>
                </div>

                <div class="space-y-1 pt-1 border-t border-zinc-800/80">
                  <UButton
                    v-if="me.portal.authentikUserSettingsUrl"
                    :to="me.portal.authentikUserSettingsUrl"
                    target="_blank"
                    external
                    block
                    size="xs"
                    color="neutral"
                    variant="ghost"
                    icon="i-lucide-user-cog"
                    class="justify-start"
                  >
                    Authentik User Settings
                  </UButton>
                  <UButton
                    v-if="me.portal.authentikAdminUrl"
                    :to="me.portal.authentikAdminUrl"
                    target="_blank"
                    external
                    block
                    size="xs"
                    color="neutral"
                    variant="ghost"
                    icon="i-lucide-shield"
                    class="justify-start"
                  >
                    Authentik Admin Console
                  </UButton>
                  <UButton
                    v-if="me.authMode === 'oidc'"
                    block
                    size="xs"
                    color="error"
                    variant="ghost"
                    icon="i-lucide-log-out"
                    class="justify-start"
                    @click="handleLogout"
                  >
                    Sign out
                  </UButton>
                </div>
              </div>
            </template>
          </UPopover>
        </div>
      </div>
    </header>

    <!-- Main Portal Container -->
    <main class="flex-1 min-w-0">
      <div class="max-w-7xl mx-auto px-4 sm:px-6 py-8">
        <slot />
      </div>
    </main>
  </div>
</template>
