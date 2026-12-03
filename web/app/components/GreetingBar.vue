<script setup lang="ts">
import type { ClockFormat } from '~/types/eos'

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
  <section class="flex flex-wrap items-end justify-between gap-4 pb-2 border-b border-zinc-800/70">
    <div class="space-y-1">
      <h1 class="text-2xl sm:text-3xl font-bold tracking-tight text-zinc-100">
        {{ greeting }}, <span class="text-emerald-400">{{ username }}</span>
      </h1>
      <p v-if="showStatsSummary" class="text-sm text-zinc-400">
        {{ appCount }} {{ appCount === 1 ? 'application' : 'applications' }} available
        <span v-if="probedCount > 0" class="text-zinc-500">
          · {{ healthyCount }}/{{ probedCount }} healthy
        </span>
      </p>
    </div>

    <div class="text-right">
      <div class="text-2xl font-mono font-semibold tracking-tight text-zinc-100">
        {{ timeLabel }}
      </div>
      <div class="text-xs text-zinc-400">
        {{ dateLabel }}
      </div>
    </div>
  </section>
</template>
