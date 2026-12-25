<script lang="ts">
  import { Badge, Icon } from '@aelytud/kronos-ui';
  import type { AppView, Surface } from '$lib/home.js';
  import type { Purpose } from '$lib/purposes.js';
  import { isPinned, recordLaunch } from '$lib/state/portal.svelte.js';
  import type { HealthState, PortalApp } from '$lib/types/portal.js';
  import { hostOf } from '$lib/widgets/catalog.js';
  import type { HTMLAnchorAttributes } from 'svelte/elements';
  import AppLogo from './AppLogo.svelte';

  /** One app on the page. Everyday apps say what they are for, admin tools go by their name. */
  interface Props extends HTMLAnchorAttributes {
    app: PortalApp;
    purpose: Purpose;
    view: AppView;
    surface: Surface;
    health?: HealthState;
    /** The one that Enter opens. */
    isActive?: boolean;
    onstar: (app: PortalApp) => void;
  }
  let { app, purpose, view, surface, health, isActive = false, onstar, ...rest }: Props = $props();

  const isFavorite = $derived(isPinned(app.id));
  const title = $derived(view === 'cards' && purpose.kind !== 'admin' ? purpose.title : app.name);
  const trouble = $derived(health === 'down' ? 'Not working' : health === 'degraded' ? 'Slow' : '');
  const second = $derived(view === 'compact' ? (purpose.kind === 'admin' || purpose.title === app.name ? purpose.what : purpose.title) : [title === app.name ? '' : app.name, hostOf(app.launchUrl)].filter(Boolean).join(', '));
  const label = $derived(isFavorite ? 'Remove from favorites' : 'Add to favorites');
</script>

<div class="ai is-{view}" data-key-scope data-app={app.id}>
  <a class="sf is-{surface}" class:is-active={isActive} href={app.launchUrl} title={view === 'cards' ? undefined : [app.name, purpose.what].filter(Boolean).join('\n')} {...rest} onclick={() => recordLaunch(app.id)}>
    <AppLogo {app} size={view === 'tiles' ? 60 : view === 'cards' ? 44 : 32} />
    <span class="ai-text">
      <span class="ai-title"><strong>{title}</strong>{#if app.badge && view === 'cards'}<Badge tone="neutral">{app.badge}</Badge>{/if}</span>
      {#if view === 'cards' && purpose.what}<span class="ai-what">{purpose.what}</span>{/if}
      {#if trouble}
        <span class="ai-second"><em class:is-bad={health === 'down'}>{trouble}</em>{#if view === 'cards' && title !== app.name}, {app.name}{/if}</span>
      {:else if view !== 'tiles' && second}
        <span class="ai-second">{second}</span>
      {/if}
    </span>
  </a>
  <button type="button" class="ai-star" class:is-on={isFavorite} aria-keyshortcuts="F" aria-pressed={isFavorite} aria-label="{label}: {app.name}" title={label} onclick={() => onstar(app)}>
    {#if isFavorite}<svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><path d="m12 3.2 2.7 5.6 6.1.8-4.5 4.3 1.1 6.1-5.4-3-5.4 3 1.1-6.1-4.5-4.3 6.1-.8z" /></svg>{:else}<Icon name="star" size={16} />{/if}
  </button>
</div>

<style>
  .ai { position: relative; display: flex; min-width: 0; }
  a { flex: 1; display: flex; min-width: 0; font-size: 14px; line-height: 20px; }
  .ai-text { flex: 1; display: flex; flex-direction: column; min-width: 0; }
  .ai-title { display: flex; align-items: center; gap: var(--space-2); min-width: 0; }
  strong, .ai-second { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  strong { font-weight: 500; }
  .ai-what { color: var(--ink-muted); }
  .ai-second { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  em { font-style: normal; color: var(--warning); }
  em.is-bad { color: var(--danger); }

  .is-cards a { gap: var(--space-3); padding: var(--space-4) var(--space-12) var(--space-4) var(--space-4); }
  .is-cards strong { font-size: 16px; line-height: 22px; font-weight: 600; }
  /* The last lines of the cards in a row stand at the same height. */
  .is-cards .ai-second { margin-top: auto; padding-top: var(--space-2); }
  .is-compact a { align-items: center; gap: var(--space-3); min-height: 56px; padding: var(--space-2) var(--space-12) var(--space-2) var(--space-3); }
  .is-tiles a { flex-direction: column; align-items: center; gap: var(--space-3); padding: var(--space-5) var(--space-3) var(--space-4); text-align: center; }
  .is-tiles .ai-text { flex: none; max-width: 100%; }
  .is-tiles .ai-title { justify-content: center; }

  .ai-star { position: absolute; top: 8px; right: 8px; display: grid; place-items: center; width: 30px; height: 30px; padding: 0; border: 0; border-radius: var(--radius-md); background: none; color: var(--ink-subtle); cursor: pointer; opacity: 0; transition: opacity 120ms ease; }
  .is-compact .ai-star { top: 13px; }
  .is-tiles .ai-star { top: 4px; right: 4px; }
  .ai:hover .ai-star, .ai-star:focus-visible, .ai-star.is-on { opacity: 1; }
  .ai-star:hover { background: var(--hover); color: var(--ink); }
  .ai-star.is-on { color: var(--warning); }
  .ai-star path { fill: currentColor; stroke: currentColor; stroke-width: 1.6; stroke-linejoin: round; }
  .ai-star:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  @media (hover: none) { .ai-star { opacity: 1; } }
</style>
