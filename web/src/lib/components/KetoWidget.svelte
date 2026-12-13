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

{#if meta.enabled && widget?.available && activeWorkspaces.length}
  <section class="kw" aria-labelledby="kw-title">
    <div class="kw-head">
      <h2 id="kw-title">Running in Keto</h2>
      {#if meta.publicUrl}<a href={meta.publicUrl} target="_blank" rel="noopener noreferrer">All workspaces</a>{/if}
    </div>
    <div class="kw-list">
      {#each activeWorkspaces.slice(0, 4) as ws (ws.name)}
        <a class="kw-item" href={ws.streamUrl || meta.publicUrl || '#'} target="_blank" rel="noopener noreferrer">
          <span class="kw-icon"><Icon name={ws.icon === 'globe' ? 'globe' : ws.icon === 'code' ? 'code' : 'monitor'} size={16} /></span>
          <span class="kw-text">
            <strong>{ws.displayName}</strong>
            <Status tone={phaseTone(ws.phase)} quiet>{ws.phase === 'Ready' ? 'Running' : ws.phase}</Status>
          </span>
          <span class="kw-resume">Resume <Icon name="arrow-up-right" size={12} /></span>
        </a>
      {/each}
    </div>
  </section>
{/if}

<style>
  .kw-head { display: flex; align-items: baseline; justify-content: space-between; margin-bottom: var(--space-3); }
  .kw-head h2 { margin: 0; font-size: 15px; font-weight: 600; }
  .kw-head a { font-size: 13px; color: var(--ink-muted); }
  .kw-list { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: var(--space-3); }
  .kw-item { display: flex; align-items: center; gap: var(--space-3); padding: var(--space-3) var(--space-4); border: 1px solid var(--line); border-radius: var(--radius-md); background: var(--bg-100); color: var(--ink); text-decoration: none; transition: border-color 120ms ease; }
  .kw-item:hover { border-color: var(--line-strong); }
  .kw-item:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .kw-icon { display: grid; place-items: center; width: 32px; height: 32px; flex: none; border-radius: var(--radius-md); background: var(--inverse); color: var(--on-inverse); }
  .kw-text { display: flex; flex-direction: column; min-width: 0; flex: 1; font-size: 13px; }
  .kw-resume { display: inline-flex; align-items: center; gap: 4px; font-size: 13px; color: var(--ink-muted); }
  .kw-item:hover .kw-resume { color: var(--ink); }
</style>
