<script setup lang="ts">
import type { PortalApp, TargetHealth } from '~/types/autoland'

const props = defineProps<{
  app: PortalApp
  health?: TargetHealth
  healthEnabled: boolean
  pinned: boolean
  selected?: boolean
}>()

const emit = defineEmits<{
  togglePin: [id: string]
  launch: [id: string]
  select: [app: PortalApp]
}>()

const { isDark } = useTheme()
const imgFailed = ref(false)

watch(
  () => [props.app.iconUrl, isDark.value],
  () => {
    imgFailed.value = false
  }
)

const iconSrc = computed(() => {
  if (!props.app.iconUrl) return null
  return `${props.app.iconUrl}?theme=${isDark.value ? 'dark' : 'light'}`
})

function healthTone(state?: TargetHealth['state']): 'success' | 'warning' | 'danger' | null {
  if (state === 'up') return 'success'
  if (state === 'degraded') return 'warning'
  if (state === 'down') return 'danger'
  return null
}

function healthLabel(app: PortalApp, h?: TargetHealth): string {
  if (app.probeDisabled || h?.state === 'disabled') return 'disabled'
  if (!h || h.state === 'unknown') return 'pending'
  if (h.latencyMs !== null) return `${h.state} · ${h.latencyMs} ms`
  return h.state
}
</script>

<template>
  <article
    :class="['e-app-card', selected && 'is-selected']"
    @click="emit('select', app)"
  >
    <div class="e-app-head">
      <a
        :href="app.launchUrl"
        :target="app.openInNewTab ? '_blank' : undefined"
        :rel="app.openInNewTab ? 'noopener noreferrer' : undefined"
        class="e-app-link"
        @click.stop="emit('launch', app.id)"
      >
        <span class="e-app-glyph">
          <img
            v-if="iconSrc && !imgFailed"
            :src="iconSrc"
            :alt="app.name"
            loading="lazy"
            @error="imgFailed = true"
          >
          <KIcon v-else name="globe" />
        </span>
        <span class="e-app-name">{{ app.name }}</span>
      </a>
      <KButton
        variant="ghost"
        size="sm"
        icon="star"
        :title="pinned ? `Unpin ${app.name}` : `Pin ${app.name}`"
        @click.stop="emit('togglePin', app.id)"
      />
    </div>

    <p class="e-app-desc">
      {{ app.description || app.launchUrl }}
    </p>

    <div class="e-app-foot">
      <span>{{ app.publisher || app.group }}</span>
      <KStatus v-if="healthEnabled && !app.probeDisabled" :tone="healthTone(health?.state)">
        {{ healthLabel(app, health) }}
      </KStatus>
    </div>
  </article>
</template>
