<script setup lang="ts">
import type { KetoWidgetMetaDto, KetoWidgetResponse, KetoWorkspaceSummary } from '~/types/autoland'

const props = defineProps<{
  meta: KetoWidgetMetaDto
}>()

const api = useAutolandApi()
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

function phaseTone(phase: string): 'success' | 'warning' | 'danger' | 'info' | null {
  if (phase === 'Ready') return 'success'
  if (phase === 'Starting' || phase === 'PullingImage' || phase === 'Pending') return 'warning'
  if (phase === 'Error' || phase === 'Failed') return 'danger'
  return null
}
</script>

<template>
  <section v-if="meta.enabled && widget?.available" class="e-keto-strip">
    <div style="display: flex; align-items: center; gap: 10px">
      <KIcon name="desktop" />
      <span style="font-weight: 500">Keto workspaces</span>
      <span v-if="activeWorkspaces.length === 0" class="u-muted" style="font-size: 13px">
        No active sessions
      </span>
    </div>

    <div class="e-inline-list">
      <a
        v-for="ws in activeWorkspaces.slice(0, 4)"
        :key="ws.name"
        :href="ws.streamUrl || meta.publicUrl || '#'"
        target="_blank"
        rel="noopener noreferrer"
        class="e-chip-link"
      >
        <KStatus :tone="phaseTone(ws.phase)">{{ ws.displayName }}</KStatus>
        <KIcon name="external" />
      </a>
      <a
        v-if="meta.publicUrl"
        :href="meta.publicUrl"
        target="_blank"
        rel="noopener noreferrer"
        class="u-btn u-btn-secondary u-btn-sm"
        style="text-decoration: none"
      >
        Open Keto
      </a>
    </div>
  </section>
</template>
