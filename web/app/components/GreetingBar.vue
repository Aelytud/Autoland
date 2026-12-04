<script setup lang="ts">
import type { ClockFormat } from '~/types/autoland'

const props = defineProps<{
  username: string
  clockFormat: ClockFormat
  showStatsSummary: boolean
  appCount: number
  healthyCount: number
  probedCount: number
}>()

const now = ref(new Date())
let timer: ReturnType<typeof setInterval> | null = null

onMounted(() => {
  timer = setInterval(() => {
    now.value = new Date()
  }, 15000)
})

onBeforeUnmount(() => {
  if (timer) clearInterval(timer)
})

const greeting = computed(() => {
  const hour = now.value.getHours()
  if (hour < 12) return 'Good morning'
  if (hour < 18) return 'Good afternoon'
  return 'Good evening'
})

const timeLabel = computed(() =>
  new Intl.DateTimeFormat(undefined, {
    hour: '2-digit',
    minute: '2-digit',
    hour12: props.clockFormat === '12h'
  }).format(now.value)
)

const dateLabel = computed(() =>
  new Intl.DateTimeFormat(undefined, {
    weekday: 'long',
    month: 'short',
    day: 'numeric'
  }).format(now.value)
)
</script>

<template>
  <section class="e-greeting">
    <div>
      <div style="font-size: 16px; line-height: 24px; font-weight: 500">
        {{ greeting }}, {{ username }}
      </div>
      <div v-if="showStatsSummary" class="u-muted" style="font-size: 13px">
        <span class="u-num">{{ appCount }}</span> {{ appCount === 1 ? 'application' : 'applications' }} available
        <template v-if="probedCount > 0">
          · <span class="u-num">{{ healthyCount }}/{{ probedCount }}</span> healthy
        </template>
      </div>
    </div>
    <div style="text-align: right">
      <div class="e-greeting-clock">{{ timeLabel }}</div>
      <div class="u-muted" style="font-size: 13px">{{ dateLabel }}</div>
    </div>
  </section>
</template>
