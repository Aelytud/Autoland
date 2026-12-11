<script lang="ts">
  import { Icon, Status, type Tone } from '@aelytud/kronos-ui';
  import { portalApi } from '../api/portal.js';
  import type {
    KetoWidgetMetaDto,
    KetoWidgetResponse,
    KetoWorkspaceSummary
  } from '../types/portal.js';

  interface Props {
    meta: KetoWidgetMetaDto;
  }

  let { meta }: Props = $props();

  let widget = $state<KetoWidgetResponse | null>(null);

  async function loadKeto(): Promise<void> {
    if (!meta.enabled) return;
    try {
      if (meta.mode === 'browser_direct' && meta.publicUrl) {
        const base = meta.publicUrl.replace(/\/$/, '');
        const res = await fetch(`${base}/api/v1/workspaces`, {
          credentials: 'include',
          signal: AbortSignal.timeout(2000)
        });
        if (!res.ok) throw new Error(`${res.status}`);
        const raw = (await res.json()) as Array<{
          name: string;
          spec?: { templateRef?: string; desiredState?: string };
          status?: { phase?: string; idleShutdownAt?: string | null };
          template?: { displayName?: string; icon?: string | null };
          streamUrl?: string;
        }>;
        const workspaces: KetoWorkspaceSummary[] = raw.map((ws) => ({
          name: ws.name,
          templateRef: ws.spec?.templateRef ?? '',
          displayName: ws.template?.displayName || ws.spec?.templateRef || ws.name,
          icon: ws.template?.icon ?? null,
          phase: ws.status?.phase ?? 'Unknown',
          desiredState: ws.spec?.desiredState ?? 'Unknown',
          streamUrl: ws.streamUrl || `${base}/workspace/${encodeURIComponent(ws.name)}`,
          idleShutdownAt: ws.status?.idleShutdownAt ?? null
        }));
        widget = {
          enabled: true,
          mode: 'browser_direct',
          available: true,
          publicUrl: meta.publicUrl,
          workspaces
        };
        return;
      }
      widget = await portalApi.getKetoWidget();
    } catch {
      widget = {
        enabled: true,
        mode: meta.mode,
        available: false,
        publicUrl: meta.publicUrl,
        workspaces: []
      };
    }
  }

  $effect(() => {
    void loadKeto();
  });

  const activeWorkspaces = $derived(
    (widget?.workspaces ?? []).filter(
      (w) => w.desiredState === 'Running' || w.phase === 'Ready'
    )
  );

  function phaseTone(phase: string): Tone | undefined {
    if (phase === 'Ready') return 'success';
    if (phase === 'Starting' || phase === 'PullingImage' || phase === 'Pending') return 'warning';
    if (phase === 'Error' || phase === 'Failed') return 'danger';
    return undefined;
  }
</script>

{#if meta.enabled && widget?.available}
  <section class="e-keto-strip">
    <div style="display: flex; align-items: center; gap: 8px">
      <span class="e-keto-ico" aria-hidden="true">
        <Icon name="terminal" size={16} />
      </span>
      <span style="font-weight: 500">Keto workspaces</span>
      {#if activeWorkspaces.length > 0}
        <span class="u-muted u-num" style="font-size: 12px">{activeWorkspaces.length} live</span>
      {:else}
        <span class="u-muted" style="font-size: 13px">No active sessions</span>
      {/if}
    </div>

    <div class="e-inline-list">
      {#each activeWorkspaces.slice(0, 4) as ws (ws.name)}
        <a
          href={ws.streamUrl || meta.publicUrl || '#'}
          target="_blank"
          rel="noopener noreferrer"
          class="e-chip-link"
        >
          <Status tone={phaseTone(ws.phase)}>{ws.displayName}</Status>
          <Icon name="external" />
        </a>
      {/each}
      {#if meta.publicUrl}
        <a
          href={meta.publicUrl}
          target="_blank"
          rel="noopener noreferrer"
          class="u-btn u-btn-secondary u-btn-sm"
          style="text-decoration: none"
        >
          Open Keto
        </a>
      {/if}
    </div>
  </section>
{/if}
