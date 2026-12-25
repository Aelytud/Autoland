<script lang="ts">
  import { BrandMark, Icon, LogoImage, brandIcon, getKronosTheme } from '@aelytud/kronos-ui';
  import { iconUrlForTheme, resolveBrandIcon, resolveFallbackUiIcon } from '$lib/icons.js';
  import { logoCandidates } from '$lib/logos.js';
  import { home } from '$lib/state/home.svelte.js';
  import type { PortalApp } from '$lib/types/portal.js';

  interface Props {
    app: PortalApp;
    size: 30 | 32 | 44 | 60;
  }
  let { app, size }: Props = $props();

  const theme = $derived<'light' | 'dark'>(getKronosTheme() === 'light' ? 'light' : 'dark');
  const chosen = $derived(brandIcon(home.icons[app.id]));
  const icon = $derived(chosen ?? resolveBrandIcon(app));
  const uiIcon = $derived(resolveFallbackUiIcon(app));
</script>

<span class="al is-{size}">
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
  .al { display: grid; place-items: center; flex: none; width: 30px; height: 30px; border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink); overflow: hidden; }
  .al.is-32 { width: 32px; height: 32px; }
  .al.is-44 { width: 44px; height: 44px; border-radius: var(--radius-lg); }
  .al.is-60 { width: 60px; height: 60px; border-radius: var(--radius-lg); }
  .al-letters { font-size: 10px; font-weight: 600; color: var(--ink-muted); }
  .is-44 .al-letters { font-size: 15px; }
  .is-60 .al-letters { font-size: 20px; }
</style>
