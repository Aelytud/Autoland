<script lang="ts" module>
  import type { PortalApp, TargetHealth } from '$lib/types/portal.js';

  /** What every widget of the page shares. */
  export interface WidgetWorld {
    apps: PortalApp[];
    pins: string[];
    recent: string[];
    health: Record<string, TargetHealth>;
    hour12: boolean;
    /** What to call the person; empty when nobody is known. */
    person: string;
    /** Where links open. */
    target?: string;
    onlaunch: (id: string) => void;
  }
</script>

<script lang="ts">
  import type { Surface, Widget } from '$lib/home.js';
  import Apps from './Apps.svelte';
  import Clock from './Clock.svelte';
  import Cluster from './Cluster.svelte';
  import Days from './Days.svelte';
  import Decor from './Decor.svelte';
  import Feed from './Feed.svelte';
  import Own from './Own.svelte';
  import Service from './Service.svelte';
  import State from './State.svelte';
  import Timer from './Timer.svelte';
  import Weather from './Weather.svelte';
  import { appFor, appNameOf, flag, str, styleOf, typeOf } from './catalog.js';

  interface Props {
    widget: Widget;
    world: WidgetWorld;
    surface: Surface;
    /**
     * `page` shows what there is. `example` shows made up things and loads nothing, for the list of
     * widgets. `preview` shows the real thing, and examples where nothing is chosen yet.
     */
    mode?: 'page' | 'example' | 'preview';
    /** Whether the person may see what it shows. */
    isOpen?: boolean;
    onsetup?: () => void;
    onremove?: () => void;
    onconfig?: (config: Record<string, unknown>) => void;
  }
  let { widget, world, surface, mode = 'page', isOpen = true, onsetup, onremove, onconfig }: Props = $props();

  const type = $derived(typeOf(widget.kind));
  const config = $derived(widget.config);
  const look = $derived(styleOf(widget)?.value ?? '');
  const sample = $derived(mode !== 'page');
  const app = $derived(appFor(widget.kind, world.apps));
  let feedName = $state('');
  const usualTitle = $derived(widget.kind !== 'apps' ? (type?.label ?? '') : config.source === 'recent' ? 'Recently opened' : config.source === 'chosen' ? 'Apps' : 'Favorites');
  const title = $derived(flag(config, 'hideTitle') ? '' : widget.title || (widget.kind === 'feed' ? feedName : '') || (type?.hasTitle ? usualTitle : ''));
  const frame = $derived((['outline', 'filled', 'glass', 'plain'] as const).find((f) => f === config.frame) ?? surface);
  /** Pictures and pages reach to the edge of the frame. */
  const isFull = $derived(['picture', 'page', 'search', 'drawing'].includes(widget.kind));
</script>

<section class="w sf is-{frame} of-{widget.kind}" class:is-full={isFull} class:has-title={Boolean(title)} aria-label={title || (widget.kind === 'heading' && str(config, 'text')) || widget.title || type?.label}>
  {#if title}
    <div class="w-title" role={mode === 'page' ? 'heading' : undefined} aria-level={mode === 'page' ? 3 : undefined}>{#if app && mode === 'page'}<a href={app.launchUrl} target={world.target} rel={world.target ? 'noopener noreferrer' : undefined} onclick={() => world.onlaunch(app.id)}>{title}</a>{:else}{title}{/if}</div>
  {/if}
  <div class="w-body">
    {#if !isOpen}
      <State text="{appNameOf(widget.kind) ?? 'This'} is no longer available to you." action={onremove ? 'Remove' : undefined} onclick={onremove} />
    {:else if widget.kind === 'clock'}
      <Clock {config} {look} hour12={world.hour12} {sample} {onsetup} />
    {:else if widget.kind === 'timer'}
      <Timer {config} {look} {title} name={widget.title} {onconfig} />
    {:else if widget.kind === 'greeting' || widget.kind === 'heading' || widget.kind === 'drawing'}
      <Decor kind={widget.kind} {config} {look} person={world.person} hour12={world.hour12} isStill={mode === 'example'} />
    {:else if widget.kind === 'calendar' || widget.kind === 'countdown'}
      <Days kind={widget.kind} {config} {look} {sample} {onsetup} />
    {:else if widget.kind === 'weather'}
      <Weather {config} {look} {sample} {onsetup} />
    {:else if widget.kind === 'cluster'}
      <Cluster {look} sample={mode === 'example'} />
    {:else if widget.kind === 'feed'}
      <Feed {config} {look} target={world.target} {sample} {onsetup} onname={(name) => (feedName = name)} />
    {:else if widget.kind === 'app' || widget.kind === 'apps' || widget.kind === 'links' || widget.kind === 'status'}
      <Apps kind={widget.kind} {config} {look} {sample} {onsetup} {...world} />
    {:else if widget.kind === 'note' || widget.kind === 'todo' || widget.kind === 'picture' || widget.kind === 'page' || widget.kind === 'search'}
      <Own kind={widget.kind} {config} {look} {title} target={world.target} {sample} {onsetup} {onconfig} />
    {:else if (widget.kind === 'halcyon' || widget.kind === 'homemanager' || widget.kind === 'acheron' || widget.kind === 'keto') && app}
      <Service {app} kind={widget.kind} {config} {look} isUp={world.health[app.id]?.state === 'up' || !world.health[app.id]} target={world.target} sample={mode === 'example'} />
    {:else}
      <State text="This is no longer available to you." />
    {/if}
  </div>
</section>

<style>
  .w { position: relative; display: flex; flex-direction: column; gap: var(--space-2); min-width: 0; min-height: 0; padding: var(--space-4); overflow: hidden; }
  .w.has-title:not(.is-full) { padding-top: var(--space-3); }
  .w.is-plain:not(.is-full), .w.is-plain.has-title:not(.is-full) { padding: var(--space-2) var(--space-1); }
  .w-title { flex: none; margin: 0; font-size: 13px; line-height: 20px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .w-title a { color: inherit; text-decoration: none; }
  .w-title a:hover { text-decoration: underline; text-underline-offset: 3px; }
  .w-title a:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; border-radius: 2px; }
  .w-body { container: w / size; flex: 1; min-height: 0; }

  .w.is-full { gap: 0; padding: 0; }
  .w.is-full .w-title { padding: var(--space-3) var(--space-4) var(--space-2); }
  .of-page.has-title .w-body { border-top: 1px solid var(--line); }
  /* The name of a picture stands on the picture. */
  .of-picture .w-title { position: absolute; inset: auto 0 0; z-index: 1; padding: var(--space-2) var(--space-4); background: rgb(0 0 0 / 0.6); color: white; pointer-events: none; }
  .of-search:focus-within { outline: 2px solid var(--focus); outline-offset: 2px; }
  .of-calendar, .of-clock { padding: var(--space-3) var(--space-4); }
  .w.of-heading, .w.of-greeting { padding: var(--space-2) var(--space-4); }
  .w.is-plain:is(.of-heading, .of-greeting) { padding: 0; }
  .of-app { padding: var(--space-3) var(--space-4); }

  /* Lists and large numbers look the same in every widget. */
  .w :global(.w-list) { list-style: none; height: 100%; margin: 0; padding: 0; overflow: auto; scrollbar-width: thin; }
  .w :global(.w-list > li + li) { border-top: 1px solid var(--line); }
  /* Wide frames show lists in columns. */
  @container w (min-width: 660px) {
    .w :global(.w-list) { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); align-content: start; column-gap: var(--space-8); }
    .w :global(.w-list > li:nth-child(2)) { border-top: 0; }
    .w :global(.w-list > li:only-child) { grid-column: 1 / -1; }
  }
  @container w (min-width: 1020px) {
    .w :global(.w-list) { grid-template-columns: repeat(3, minmax(0, 1fr)); }
    .w :global(.w-list > li:nth-child(3)) { border-top: 0; }
  }
  .w :global(.w-list.is-tight > li + li) { border-top: 0; }
  .w :global(.w-row) { display: flex; align-items: center; gap: var(--space-3); min-height: 36px; color: var(--ink); font-size: 14px; line-height: 20px; text-decoration: none; }
  .w :global(li.w-row:has(.dy-name)) { min-height: 48px; }
  .w :global(.w-list.is-tight .w-row) { min-height: 40px; margin: 0; }
  .w :global(a.w-row:hover .w-name) { text-decoration: underline; text-underline-offset: 3px; }
  .w :global(a.w-row:focus-visible) { outline: 2px solid var(--focus); outline-offset: -2px; border-radius: var(--radius-sm); }
  .w :global(.w-row > :first-child:not(.al, .u-logo)) { flex: 1; }
  .w :global(.w-name) { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .w :global(.w-side) { flex: none; font-size: 13px; line-height: 18px; color: var(--ink-muted); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .w :global(.w-row .w-side) { max-width: 50%; }
  .w :global(.w-row em) { flex: none; font-size: 13px; font-style: normal; color: var(--warning); }
  .w :global(.w-row em.is-bad) { color: var(--danger); }
  .w :global(.w-big) { flex: none; display: flex; flex-wrap: wrap; align-items: baseline; gap: 0 var(--space-2); max-height: 2.36em; margin: 0; overflow: hidden; font-size: clamp(28px, min(36cqh, 16cqw), 96px); line-height: 1.18; font-weight: 600; letter-spacing: -0.02em; font-variant-numeric: tabular-nums; }
  .w :global(.w-big small) { font-size: clamp(14px, 0.36em, 24px); line-height: 1.4; font-weight: 400; letter-spacing: 0; color: var(--ink-muted); }
</style>
