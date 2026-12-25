<script lang="ts">
  import { BrandMark, Icon, LogoImage, brandIcon, getKronosTheme } from '@aelytud/kronos-ui';
  import { iconUrlForTheme, resolveBrandIcon, resolveFallbackUiIcon } from '$lib/icons.js';
  import { logoCandidates } from '$lib/logos.js';
  import { home } from '$lib/state/home.svelte.js';
  import type { PortalApp } from '$lib/types/portal.js';

  interface Props {
    app: PortalApp;
    size: number;
  }
  let { app, size }: Props = $props();

  const theme = $derived<'light' | 'dark'>(getKronosTheme() === 'light' ? 'light' : 'dark');
  const chosen = $derived(brandIcon(home.icons[app.id]));
  const icon = $derived(chosen ?? resolveBrandIcon(app));
  const uiIcon = $derived(resolveFallbackUiIcon(app));
</script>

<span class="al" class:is-large={size >= 44} style:width="{size}px" style:height="{size}px" style:--letters="{Math.max(10, Math.round(size / 3))}px">
  {#if chosen}
    <BrandMark icon={chosen} size={Math.round(size * 0.5)} />
  {:else}
    <LogoImage sources={logoCandidates(app, icon?.slug, app.iconUrl ? iconUrlForTheme(app.iconUrl, theme) : null)} size={Math.round(size * 0.62)} dark={theme === 'dark'}>
      {#snippet fallback()}
        {#if icon}
          <BrandMark {icon} size={Math.round(size * 0.5)} />
        {:else if uiIcon}
          <Icon name={uiIcon} size={Math.round(size * 0.5)} />
        {:else}
          <span class="al-letters">{app.name.slice(0, 2)}</span>
        {/if}
      {/snippet}
    </LogoImage>
  {/if}
</span>

<style>
  .al { display: grid; place-items: center; flex: none; border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink); overflow: hidden; }
  .al.is-large { border-radius: var(--radius-lg); }
  .al-letters { font-size: var(--letters); font-weight: 600; color: var(--ink-muted); }
</style>
