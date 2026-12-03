<script setup lang="ts">
import type { DensityMode, PortalApp, TargetHealth } from '~/types/eos'

const props = defineProps<{
  app: PortalApp
  health?: TargetHealth
  healthEnabled: boolean
  pinned: boolean
  density: DensityMode
}>()

const emit = defineEmits<{
  togglePin: [id: string]
  launch: [id: string]
}>()

const imgFailed = ref(false)

watch(
  () => props.app.iconUrl,
  () => {
    imgFailed.value = false
  }
)

const resolvedIconName = computed(() => {
  const raw = props.app.iconName
  if (!raw) return null
  if (raw.startsWith('i-')) return raw
  if (raw.startsWith('lucide:')) return `i-lucide-${raw.slice(7)}`
  if (raw.startsWith('mdi:')) return `i-mdi-${raw.slice(4)}`
  return raw
})

const monogram = computed(() => {
  const words = props.app.name.trim().split(/\s+/)
  if (words.length >= 2) {
    return `${words[0]?.[0] ?? ''}${words[1]?.[0] ?? ''}`.toUpperCase()
  }
  return props.app.name.slice(0, 2).toUpperCase()
})

const healthDotClass = computed(() => {
  switch (props.health?.state) {
    case 'up':
      return 'bg-emerald-400 shadow-[0_0_8px_rgba(16,185,129,0.5)]'
    case 'degraded':
      return 'bg-amber-400'
    case 'down':
      return 'bg-rose-500'
    case 'disabled':
      return 'bg-zinc-600'
    default:
      return 'bg-zinc-600'
  }
})

const healthTooltip = computed(() => {
  if (!props.healthEnabled) return ''
  if (props.app.probeDisabled || props.health?.state === 'disabled') {
    return 'Health probing disabled'
  }
  if (!props.health || props.health.state === 'unknown') {
    return 'Awaiting health check'
  }
  const parts = [`Status: ${props.health.state.toUpperCase()}`]
  if (props.health.httpStatus !== null) parts.push(`HTTP ${props.health.httpStatus}`)
  if (props.health.latencyMs !== null) parts.push(`${props.health.latencyMs}ms`)
  if (props.health.message) parts.push(props.health.message)
  return parts.join(' · ')
})
</script>

<template>
  <!-- Compact Row Mode -->
  <div
    v-if="density === 'compact'"
    class="group relative flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-xl bg-zinc-900/70 backdrop-blur border border-zinc-800/80 hover:border-emerald-500/40 transition-colors"
  >
    <a
      :href="app.launchUrl"
      :target="app.openInNewTab ? '_blank' : undefined"
      :rel="app.openInNewTab ? 'noopener noreferrer' : undefined"
      class="flex items-center gap-3 min-w-0 flex-1"
      @click="emit('launch', app.id)"
    >
      <div class="size-8 rounded-lg bg-zinc-800/90 border border-zinc-700/70 flex items-center justify-center shrink-0 overflow-hidden">
        <img
          v-if="app.iconUrl && !imgFailed"
          :src="`${app.iconUrl}?theme=dark`"
          :alt="app.name"
          class="size-5 object-contain"
          loading="lazy"
          @error="imgFailed = true"
        />
        <UIcon v-else-if="resolvedIconName" :name="resolvedIconName" class="size-4 text-emerald-400" />
        <span v-else class="text-xs font-semibold text-emerald-300">{{ monogram }}</span>
      </div>

      <div class="min-w-0 flex-1">
        <div class="flex items-center gap-2">
          <span class="text-sm font-medium text-zinc-100 truncate group-hover:text-emerald-300 transition-colors">
            {{ app.name }}
          </span>
          <UBadge v-if="app.badge" color="primary" variant="soft" size="xs">
            {{ app.badge }}
          </UBadge>
        </div>
        <p v-if="app.description" class="text-xs text-zinc-500 truncate">
          {{ app.description }}
        </p>
      </div>
    </a>

    <div class="flex items-center gap-2 shrink-0">
      <UTooltip v-if="healthEnabled && !app.probeDisabled" :text="healthTooltip">
        <span class="size-2 rounded-full inline-block" :class="healthDotClass" />
      </UTooltip>
      <button
        type="button"
        class="p-1 rounded-md text-zinc-500 hover:text-amber-400 transition-colors cursor-pointer"
        :class="pinned ? 'text-amber-400 opacity-100' : 'opacity-60 group-hover:opacity-100'"
        :aria-label="pinned ? `Unpin ${app.name}` : `Pin ${app.name}`"
        @click.stop="emit('togglePin', app.id)"
      >
        <UIcon :name="pinned ? 'i-lucide-star' : 'i-lucide-star'" class="size-3.5" />
      </button>
    </div>
  </div>

  <!-- Grid Card Mode -->
  <div
    v-else
    class="group relative flex flex-col justify-between rounded-xl bg-zinc-900/70 backdrop-blur border border-zinc-800/80 hover:border-emerald-500/40 p-4 transition-all hover:bg-zinc-900/90"
  >
    <a
      :href="app.launchUrl"
      :target="app.openInNewTab ? '_blank' : undefined"
      :rel="app.openInNewTab ? 'noopener noreferrer' : undefined"
      class="block space-y-3"
      @click="emit('launch', app.id)"
    >
      <div class="flex items-start justify-between gap-3">
        <div class="flex items-center gap-3 min-w-0">
          <div class="size-10 rounded-lg bg-zinc-800/90 border border-zinc-700/70 flex items-center justify-center shrink-0 overflow-hidden">
            <img
              v-if="app.iconUrl && !imgFailed"
              :src="`${app.iconUrl}?theme=dark`"
              :alt="app.name"
              class="size-6 object-contain"
              loading="lazy"
              @error="imgFailed = true"
            />
            <UIcon v-else-if="resolvedIconName" :name="resolvedIconName" class="size-5 text-emerald-400" />
            <span v-else class="text-sm font-semibold text-emerald-300">{{ monogram }}</span>
          </div>
          <div class="min-w-0">
            <h3 class="font-semibold text-sm text-zinc-100 truncate group-hover:text-emerald-300 transition-colors">
              {{ app.name }}
            </h3>
            <p class="text-xs text-zinc-500 truncate">
              {{ app.publisher || app.group }}
            </p>
          </div>
        </div>

        <div class="flex items-center gap-1.5 shrink-0 pr-6">
          <UBadge v-if="app.badge" color="primary" variant="soft" size="xs">
            {{ app.badge }}
          </UBadge>
          <UTooltip v-if="healthEnabled && !app.probeDisabled" :text="healthTooltip">
            <span class="size-2.5 rounded-full inline-block" :class="healthDotClass" />
          </UTooltip>
        </div>
      </div>

      <p class="text-xs text-zinc-400 line-clamp-2 min-h-[2rem]">
        {{ app.description || app.launchUrl }}
      </p>

      <div v-if="app.tags.length" class="flex flex-wrap gap-1 pt-0.5">
        <UBadge
          v-for="tag in app.tags.slice(0, 4)"
          :key="tag"
          color="neutral"
          variant="subtle"
          size="xs"
        >
          {{ tag }}
        </UBadge>
      </div>
    </a>

    <!-- Pin Button positioned cleanly in top-right -->
    <button
      type="button"
      class="absolute top-3.5 right-3.5 p-1 rounded-md transition-all cursor-pointer"
      :class="
        pinned
          ? 'text-amber-400 opacity-100'
          : 'text-zinc-500 hover:text-amber-300 opacity-0 group-hover:opacity-100 focus:opacity-100'
      "
      :aria-label="pinned ? `Unpin ${app.name}` : `Pin ${app.name}`"
      @click.stop="emit('togglePin', app.id)"
    >
      <UIcon name="i-lucide-star" class="size-4" />
    </button>
  </div>
</template>
