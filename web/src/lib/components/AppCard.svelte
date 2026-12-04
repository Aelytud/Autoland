<script lang="ts">
  import { Button, Icon, Status, getKronosTheme, type Tone } from '@aelytud/kronos-ui';
  import type { PortalApp, TargetHealth } from '../types/autoland.js';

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

  let imgFailed = $state(false);
  const activeTheme = $derived(getKronosTheme());
  const isDark = $derived(
    activeTheme === 'graphite' || activeTheme === 'ink' || activeTheme === 'coal'
  );

  $effect(() => {
    void app.iconUrl;
    void isDark;
    imgFailed = false;
  });

  const iconSrc = $derived(
    app.iconUrl ? `${app.iconUrl}?theme=${isDark ? 'dark' : 'light'}` : null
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

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<article
  class={['e-app-card', selected ? 'is-selected' : ''].filter(Boolean).join(' ')}
  onclick={() => onselect?.(app)}
>
  <div class="e-app-head">
    <a
      href={app.launchUrl}
      target={app.openInNewTab ? '_blank' : undefined}
      rel={app.openInNewTab ? 'noopener noreferrer' : undefined}
      class="e-app-link"
      onclick={(ev) => {
        ev.stopPropagation();
        onlaunch?.(app.id);
      }}
    >
      <span class="e-app-glyph">
        {#if iconSrc && !imgFailed}
          <img
            src={iconSrc}
            alt={app.name}
            loading="lazy"
            onerror={() => {
              imgFailed = true;
            }}
          />
        {:else}
          <Icon name="external" />
        {/if}
      </span>
      <span class="e-app-name">{app.name}</span>
    </a>
    <Button
      variant="ghost"
      size="sm"
      icon={pinned ? 'check' : 'plus'}
      tooltip={pinned ? `Unpin ${app.name}` : `Pin ${app.name}`}
      onclick={(ev) => {
        ev.stopPropagation();
        ontogglepin?.(app.id);
      }}
    />
  </div>

  <p class="e-app-desc">
    {app.description || app.launchUrl}
  </p>

  <div class="e-app-foot">
    <span>{app.publisher || app.group}</span>
    {#if healthEnabled && !app.probeDisabled}
      <Status tone={healthTone(health?.state)}>
        {healthLabel(app, health)}
      </Status>
    {/if}
  </div>
</article>
