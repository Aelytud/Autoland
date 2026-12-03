<script setup lang="ts">
import type { DensityMode, MeResponse, PortalApp, TargetHealth } from '~/types/eos'

const props = defineProps<{
  apps: PortalApp[]
  health: Record<string, TargetHealth>
  healthEnabled: boolean
  me: MeResponse | null
  density: DensityMode
}>()

const open = defineModel<boolean>('open', { default: false })

const emit = defineEmits<{
  launch: [id: string]
  refresh: []
  toggleDensity: []
}>()

const query = ref('')
const selectedIndex = ref(0)
const inputEl = ref<HTMLInputElement | null>(null)

interface PaletteEntry {
  kind: 'app' | 'action'
  id: string
  title: string
  subtitle: string
  icon?: string
  iconUrl?: string | null
  badge?: string
  health?: TargetHealth
  app?: PortalApp
  run?: () => void
}

function fuzzyScore(text: string, needle: string): number {
  const hay = text.toLowerCase()
  if (hay.startsWith(needle)) return 100
  if (hay.includes(needle)) return 60
  let hi = 0
  let ni = 0
  while (hi < hay.length && ni < needle.length) {
    if (hay[hi] === needle[ni]) ni++
    hi++
  }
  return ni === needle.length ? 20 : 0
}

const results = computed<PaletteEntry[]>(() => {
  const q = query.value.trim().toLowerCase()

  const scoredApps = props.apps
    .map((app) => {
      if (!q) return { app, score: 1 }
      const score = Math.max(
        fuzzyScore(app.name, q) * 2,
        fuzzyScore(app.slug, q) * 1.5,
        fuzzyScore(app.group, q),
        fuzzyScore(app.publisher || '', q),
        fuzzyScore(app.description || '', q),
        ...app.tags.map((t) => fuzzyScore(t, q) * 1.2)
      )
      return { app, score }
    })
    .filter((entry) => entry.score > 0)
    .sort((a, b) => b.score - a.score)
    .slice(0, 12)
    .map(
      ({ app }): PaletteEntry => ({
        kind: 'app',
        id: `app:${app.id}`,
        title: app.name,
        subtitle: `${app.group}${app.description ? ` · ${app.description}` : ''}`,
        icon: app.iconName || 'i-lucide-app-window',
        iconUrl: app.iconUrl,
        badge: app.badge || undefined,
        health: props.health[app.id],
        app
      })
    )

  const actions: PaletteEntry[] = [
    {
      kind: 'action',
      id: 'action:refresh',
      title: 'Refresh Catalog',
      subtitle: 'Re-fetch authorized apps from Authentik',
      icon: 'i-lucide-refresh-cw',
      run: () => emit('refresh')
    },
    {
      kind: 'action',
      id: 'action:density',
      title:
        props.density === 'grid' ? 'Switch to Compact View' : 'Switch to Grid View',
      subtitle: 'Change portal card layout density',
      icon: props.density === 'grid' ? 'i-lucide-list' : 'i-lucide-layout-grid',
      run: () => emit('toggleDensity')
    }
  ]

  if (props.me?.widgets.keto.enabled && props.me.widgets.keto.publicUrl) {
    const ketoUrl = props.me.widgets.keto.publicUrl
    actions.push({
      kind: 'action',
      id: 'action:keto',
      title: 'Open Keto Workspaces',
      subtitle: 'Launch desktop streaming portal',
      icon: 'i-lucide-monitor-play',
      run: () => {
        window.open(ketoUrl, '_blank', 'noopener,noreferrer')
      }
    })
  }

  const filteredActions = q
    ? actions.filter((a) => fuzzyScore(`${a.title} ${a.subtitle}`, q) > 0)
    : actions

  return [...scoredApps, ...filteredActions]
})

watch(open, (val) => {
  if (val) {
    query.value = ''
    selectedIndex.value = 0
    nextTick(() => {
      inputEl.value?.focus()
    })
  }
})

watch(results, (list) => {
  if (selectedIndex.value >= list.length) {
    selectedIndex.value = Math.max(0, list.length - 1)
  }
})

function executeEntry(entry: PaletteEntry, forceNewTab = false) {
  open.value = false
  if (entry.kind === 'app' && entry.app) {
    emit('launch', entry.app.id)
    if (forceNewTab || entry.app.openInNewTab) {
      window.open(entry.app.launchUrl, '_blank', 'noopener,noreferrer')
    } else {
      window.location.href = entry.app.launchUrl
    }
    return
  }
  entry.run?.()
}

function handleKeydown(ev: KeyboardEvent) {
  const isCmdK = (ev.metaKey || ev.ctrlKey) && ev.key.toLowerCase() === 'k'
  const isSlash =
    ev.key === '/' &&
    !open.value &&
    !(ev.target instanceof HTMLInputElement || ev.target instanceof HTMLTextAreaElement)

  if (isCmdK || isSlash) {
    ev.preventDefault()
    open.value = !open.value
    return
  }

  if (!open.value) return

  if (ev.key === 'ArrowDown') {
    ev.preventDefault()
    if (results.value.length > 0) {
      selectedIndex.value = (selectedIndex.value + 1) % results.value.length
    }
  } else if (ev.key === 'ArrowUp') {
    ev.preventDefault()
    if (results.value.length > 0) {
      selectedIndex.value =
        (selectedIndex.value - 1 + results.value.length) % results.value.length
    }
  } else if (ev.key === 'Enter') {
    const selected = results.value[selectedIndex.value]
    if (selected) {
      ev.preventDefault()
      executeEntry(selected, ev.metaKey || ev.ctrlKey)
    }
  }
}

onMounted(() => {
  window.addEventListener('keydown', handleKeydown)
})

onBeforeUnmount(() => {
  window.removeEventListener('keydown', handleKeydown)
})
</script>

<template>
  <UModal v-model:open="open">
    <template #content>
      <div class="bg-zinc-900 border border-zinc-800 rounded-xl overflow-hidden shadow-2xl">
        <div class="flex items-center gap-3 px-4 py-3 border-b border-zinc-800">
          <UIcon name="i-lucide-search" class="size-4 text-zinc-400 shrink-0" />
          <input
            ref="inputEl"
            v-model="query"
            type="text"
            placeholder="Jump to application, tag, or action..."
            class="w-full bg-transparent text-sm text-zinc-100 placeholder-zinc-500 focus:outline-none"
          />
          <UKbd size="sm">ESC</UKbd>
        </div>

        <div class="max-h-96 overflow-y-auto p-2 space-y-1">
          <div v-if="results.length === 0" class="py-10 text-center text-sm text-zinc-500">
            No matching applications or commands
          </div>

          <button
            v-for="(entry, idx) in results"
            :key="entry.id"
            type="button"
            class="w-full flex items-center justify-between gap-3 px-3 py-2.5 rounded-lg text-left transition-colors cursor-pointer"
            :class="
              idx === selectedIndex
                ? 'bg-emerald-500/15 border border-emerald-500/30 text-zinc-100'
                : 'border border-transparent hover:bg-zinc-800/70 text-zinc-300'
            "
            @mouseenter="selectedIndex = idx"
            @click="executeEntry(entry, false)"
          >
            <div class="flex items-center gap-3 min-w-0">
              <div class="size-7 rounded-md bg-zinc-800 border border-zinc-700/70 flex items-center justify-center shrink-0 overflow-hidden">
                <img
                  v-if="entry.iconUrl"
                  :src="`${entry.iconUrl}?theme=dark`"
                  :alt="entry.title"
                  class="size-4 object-contain"
                />
                <UIcon
                  v-else
                  :name="entry.icon || 'i-lucide-terminal'"
                  class="size-4 text-emerald-400"
                />
              </div>
              <div class="min-w-0">
                <div class="text-sm font-medium truncate">{{ entry.title }}</div>
                <div class="text-xs text-zinc-500 truncate">{{ entry.subtitle }}</div>
              </div>
            </div>

            <div class="flex items-center gap-2 shrink-0">
              <UBadge v-if="entry.badge" color="primary" variant="soft" size="xs">
                {{ entry.badge }}
              </UBadge>
              <span
                v-if="healthEnabled && entry.health && entry.kind === 'app'"
                class="size-2 rounded-full"
                :class="
                  entry.health.state === 'up'
                    ? 'bg-emerald-400'
                    : entry.health.state === 'degraded'
                      ? 'bg-amber-400'
                      : entry.health.state === 'down'
                        ? 'bg-rose-500'
                        : 'bg-zinc-600'
                "
              />
              <UIcon
                :name="entry.kind === 'app' ? 'i-lucide-corner-down-left' : 'i-lucide-zap'"
                class="size-3.5 text-zinc-500"
              />
            </div>
          </button>
        </div>

        <div class="px-4 py-2 border-t border-zinc-800/90 bg-zinc-950/60 flex items-center justify-between text-[11px] text-zinc-500">
          <span>↑↓ navigate · ↵ open · ⌘↵ new tab</span>
          <span>{{ apps.length }} apps indexed</span>
        </div>
      </div>
    </template>
  </UModal>
</template>
