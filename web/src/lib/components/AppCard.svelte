<script lang="ts">
  import { AppTile, getKronosTheme, type Tone } from '@aelytud/kronos-ui';
  import type { PortalApp, TargetHealth } from '../types/portal.js';

  interface Props {
    app: PortalApp;
    health?: TargetHealth;
    healthEnabled: boolean;
    pinned: boolean;
    selected?: boolean;
    onselect?: (app: PortalApp) => void;
    ontogglepin?: (id: string) => void;
    onlaunch?: (id: string) => void;
  }

  let {
    app,
    health,
    healthEnabled,
    pinned,
    selected = false,
    onselect,
    ontogglepin,
    onlaunch
  }: Props = $props();

  const activeTheme = $derived(getKronosTheme());
  const isDark = $derived(activeTheme !== 'light');

  const iconSrc = $derived(
    app.iconUrl ? `${app.iconUrl}?theme=${isDark ? 'dark' : 'light'}` : undefined
  );

  function healthTone(state?: TargetHealth['state']): Tone | undefined {
    if (state === 'up') return 'success';
    if (state === 'degraded') return 'warning';
    if (state === 'down') return 'danger';
    return undefined;
  }

  function healthLabel(item: PortalApp, h?: TargetHealth): string {
    if (item.probeDisabled || h?.state === 'disabled') return 'disabled';
    if (!h || h.state === 'unknown') return 'pending';
    if (h.latencyMs !== null) return `${h.state} · ${h.latencyMs} ms`;
    return h.state;
  }
</script>

<AppTile
  name={app.name}
  description={app.description || app.launchUrl}
  href={app.launchUrl}
  image={iconSrc}
  external={app.openInNewTab}
  favorite={pinned}
  onfavorite={() => ontogglepin?.(app.id)}
  meta={app.publisher || app.group}
  badge={app.badge ?? undefined}
  statusTone={healthEnabled && !app.probeDisabled ? healthTone(health?.state) : undefined}
  statusLabel={healthEnabled && !app.probeDisabled ? healthLabel(app, health) : undefined}
  {selected}
  oninspect={() => onselect?.(app)}
  onclick={() => onlaunch?.(app.id)}
/>
