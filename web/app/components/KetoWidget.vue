<script setup lang="ts">
import type { KetoWidgetMetaDto, KetoWidgetResponse, KetoWorkspaceSummary } from '~/types/eos'

const props = defineProps<{
  meta: KetoWidgetMetaDto
}>()

const api = useEosApi()
const widget = ref<KetoWidgetResponse | null>(null)

async function loadKeto() {
  if (!props.meta.enabled) return
  try {
    if (props.meta.mode === 'browser-direct' && props.meta.publicUrl) {
      const base = props.meta.publicUrl.replace(/\/$/, '')
      const raw = await $fetch<
        Array<{
          name: string
          spec?: { templateRef?: string; desiredState?: string }
          status?: { phase?: string; idleShutdownAt?: string | null }
          template?: { displayName?: string; icon?: string | null }
          streamUrl?: string
        }>
      >(`${base}/api/v1/workspaces`, {
        credentials: 'include',
        timeout: 2000
      })
      const workspaces: KetoWorkspaceSummary[] = raw.map((ws) => ({
        name: ws.name,
        templateRef: ws.spec?.templateRef ?? '',
        displayName: ws.template?.displayName || ws.spec?.templateRef || ws.name,
        icon: ws.template?.icon ?? null,
        phase: ws.status?.phase ?? 'Unknown',
        desiredState: ws.spec?.desiredState ?? 'Unknown',
        streamUrl: ws.streamUrl || `${base}/workspace/${encodeURIComponent(ws.name)}`,
        idleShutdownAt: ws.status?.idleShutdownAt ?? null
      }))
      widget.value = {
        enabled: true,
        mode: 'browser-direct',
        available: true,
        publicUrl: props.meta.publicUrl,
        workspaces
      }
      return
    }
    widget.value = await api.getKetoWidget()
  } catch {
    widget.value = {
      enabled: true,
      mode: props.meta.mode,
      available: false,
      publicUrl: props.meta.publicUrl,
      workspaces: []
    }
  }
}

onMounted(loadKeto)

const activeWorkspaces = computed(() =>
  (widget.value?.workspaces ?? []).filter((w) => w.desiredState === 'Running' || w.phase === 'Ready')
)

function phaseColor(phase: string): string {
  switch (phase) {
    case 'Ready':
      return 'bg-emerald-400'
    case 'Starting':
    case 'PullingImage':
    case 'Pending':
      return 'bg-amber-400'
    default:
      return 'bg-zinc-500'
  }
}
</script>

<template>
  <section
    v-if="meta.enabled && widget?.available"
    class="rounded-xl border border-zinc-800/80 bg-zinc-900/60 backdrop-blur px-4 py-3 flex flex-wrap items-center justify-between gap-3"
  >
    <div class="flex items-center gap-3 min-w-0">
      <div class="size-8 rounded-lg bg-emerald-500/15 border border-emerald-500/30 flex items-center justify-center text-emerald-400 shrink-0">
        <UIcon name="i-lucide-monitor-play" class="size-4" />
      </div>
      <div class="min-w-0">
        <div class="text-xs font-semibold uppercase tracking-wider text-zinc-400">
          Keto Workspaces
        </div>
        <div v-if="activeWorkspaces.length === 0" class="text-xs text-zinc-500">
          No active desktop sessions running
        </div>
      </div>
    </div>

    <div class="flex flex-wrap items-center gap-2">
      <a
        v-for="ws in activeWorkspaces.slice(0, 4)"
        :key="ws.name"
        :href="ws.streamUrl || meta.publicUrl || '#'"
        target="_blank"
        rel="noopener noreferrer"
        class="inline-flex items-center gap-2 px-3 py-1.5 rounded-lg bg-zinc-800/80 hover:bg-zinc-800 border border-zinc-700/70 hover:border-emerald-500/40 text-xs text-zinc-200 transition-colors"
      >
        <span class="size-2 rounded-full shrink-0" :class="phaseColor(ws.phase)" />
        <span class="font-medium truncate max-w-40">{{ ws.displayName }}</span>
        <span class="text-zinc-500 font-mono text-[11px]">{{ ws.phase }}</span>
        <UIcon name="i-lucide-external-link" class="size-3 text-zinc-400" />
      </a>

      <UButton
        v-if="meta.publicUrl"
        :to="meta.publicUrl"
        target="_blank"
        external
        size="xs"
        color="primary"
        variant="soft"
        icon="i-lucide-arrow-up-right"
      >
        Open Keto
      </UButton>
    </div>
  </section>
</template>
