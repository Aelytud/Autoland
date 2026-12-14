<script lang="ts">
  import { SessionRow, matchBrandIcon } from '@aelytud/kronos-ui';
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

  async function loadKeto(isCancelled: () => boolean): Promise<void> {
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
        if (isCancelled()) return;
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
      const res = await portalApi.getKetoWidget();
      if (!isCancelled()) {
        widget = res;
      }
    } catch {
      if (isCancelled()) return;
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
    let cancelled = false;
    void loadKeto(() => cancelled);
    return () => {
      cancelled = true;
    };
  });

  const activeWorkspaces = $derived(
    (widget?.workspaces ?? []).filter(
      (w) => w.desiredState === 'Running' || w.phase === 'Ready'
    )
  );

  const busyPhases = ['Starting', 'PullingImage', 'Pending'];
  const failedPhases = ['Error', 'Failed'];
</script>

{#if meta.enabled && widget?.available && activeWorkspaces.length}
  <section class="kw" aria-labelledby="kw-title">
    <div class="kw-head">
      <h2 id="kw-title">Running in Keto</h2>
      {#if meta.publicUrl}<a href={meta.publicUrl} target="_blank" rel="noopener noreferrer">All workspaces</a>{/if}
    </div>
    <!-- The same rows as Keto's own launcher (SessionRow from the kit). -->
    <div class="kw-list">
      {#each activeWorkspaces.slice(0, 4) as ws (ws.name)}
        <SessionRow
          title={ws.displayName}
          icon={matchBrandIcon({ name: ws.displayName, slug: ws.templateRef })}
          meta={ws.phase === 'Ready' ? 'running' : failedPhases.includes(ws.phase) ? 'failed' : `${ws.phase}…`}
          busy={busyPhases.includes(ws.phase)}
          bad={failedPhases.includes(ws.phase)}
          action="Switch to ↗"
          href={ws.streamUrl || meta.publicUrl || '#'}
          external
        />
      {/each}
    </div>
  </section>
{/if}

<style>
  .kw-head { display: flex; align-items: baseline; justify-content: space-between; margin-bottom: var(--space-3); }
  .kw-head h2 { margin: 0; font-size: 15px; font-weight: 600; }
  .kw-head a { font-size: 13px; color: var(--ink-muted); }
  .kw-list { display: flex; flex-direction: column; }
</style>
