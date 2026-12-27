<script lang="ts">
  /** Everything that shows apps: one, several, links to other pages and how the apps are doing. */
  import { LogoImage } from '@aelytud/kronos-ui';
  import AppLogo from '$lib/components/AppLogo.svelte';
  import { resolveBrandIcon } from '$lib/icons.js';
  import { faviconsOf } from '$lib/logos.js';
  import { purposeOf } from '$lib/purposes.js';
  import type { PortalApp, TargetHealth } from '$lib/types/portal.js';
  import { flag, hostOf, list, str, webAddress, type LinkItem } from './catalog.js';
  import State from './State.svelte';

  interface Props {
    kind: 'app' | 'apps' | 'links' | 'status';
    config: Record<string, unknown>;
    look: string;
    apps: PortalApp[];
    pins: string[];
    recent: string[];
    health: Record<string, TargetHealth>;
    target?: string;
    sample?: boolean;
    onsetup?: () => void;
    onlaunch?: (id: string) => void;
  }
  let { kind, config, look, apps, pins, recent, health, target, sample = false, onsetup, onlaunch }: Props = $props();
  const rel = $derived(target ? 'noopener noreferrer' : undefined);
  const find = (ids: string[]) => ids.map((id) => apps.find((a) => a.id === id)).filter((a): a is PortalApp => a !== undefined);
  const purpose = (a: PortalApp) => purposeOf(a, resolveBrandIcon(a)?.slug);
  const trouble = (a: PortalApp) => (health[a.id]?.state === 'down' ? 'Not working' : health[a.id]?.state === 'degraded' ? 'Slow' : '');

  const one = $derived(apps.find((a) => a.id === config.app) ?? (sample ? apps[0] : undefined));

  /** The logo grows with the frame. */
  let oneWidth = $state(0);
  let oneHeight = $state(0);
  const oneLogo = $derived.by(() => {
    if (!oneHeight) return look === 'row' ? 32 : 44;
    const room = look === 'tile' ? Math.min(oneHeight > 86 ? oneHeight - 32 : oneHeight, oneWidth * 0.62) : look === 'row' ? Math.min(oneHeight - 4, oneWidth * 0.24) : Math.min(oneHeight * 0.42, oneWidth * 0.2);
    return Math.round(Math.min(look === 'tile' ? 132 : 72, Math.max(look === 'tile' ? 28 : 32, room)));
  });

  const source = $derived(str(config, 'source', 'favorites'));
  const chosen = $derived.by(() => {
    const found = find(source === 'favorites' ? pins : source === 'recent' ? recent : list<string>(config, 'apps'));
    return found.length || !sample ? found : apps.slice(0, 6);
  });

  const SAMPLE_LINKS: LinkItem[] = [{ title: 'Wikipedia', url: 'https://www.wikipedia.org' }, { title: 'Timetable', url: 'https://www.sbb.ch' }, { title: 'Recipes', url: 'https://www.bbcgoodfood.com' }];
  const links = $derived.by(() => {
    const own = list<LinkItem>(config, 'links').map((l) => ({ title: String(l.title ?? ''), href: webAddress(l.url) })).filter((l): l is { title: string; href: string } => l.href !== null);
    return own.length || !sample ? own : SAMPLE_LINKS.map((l) => ({ title: l.title, href: l.url }));
  });
  /** Examples load nothing from the sites they name. */
  const pictureOf = (href: string) => (SAMPLE_LINKS.some((l) => l.url === href) ? [] : faviconsOf(href));

  const watched = $derived(apps.filter((a) => !a.probeDisabled && health[a.id] && health[a.id]?.state !== 'disabled'));
  const troubled = $derived(watched.filter((a) => trouble(a)));
  const working = $derived(watched.filter((a) => health[a.id]?.state === 'up'));
  const waiting = $derived(watched.length - troubled.length - working.length);
  const ordered = $derived([...troubled, ...watched.filter((a) => !trouble(a))]);
  function stateOf(a: PortalApp): string {
    const h = health[a.id];
    if (h?.state === 'up') return flag(config, 'speed', true) && h.latencyMs !== null ? `${h.latencyMs} ms` : 'Working';
    return trouble(a) || 'Checking';
  }
</script>

{#snippet logos(items: PortalApp[], hasState: boolean)}
  <ul class="ap-logos">
    {#each items as a (a.id)}
      <li>
        <a data-app={a.id} href={a.launchUrl} {target} {rel} title={hasState ? `${a.name}: ${stateOf(a)}` : a.name} onclick={() => onlaunch?.(a.id)}>
          <span class="ap-logo" class:is-off={hasState && health[a.id]?.state === 'down'}><AppLogo app={a} size={44} />{#if hasState && trouble(a)}<span class="ap-sign" class:is-bad={health[a.id]?.state === 'down'}>!</span>{/if}</span>
          {#if flag(config, 'names', true)}<span class="ap-name">{a.name}</span>{/if}
        </a>
      </li>
    {/each}
  </ul>
{/snippet}

{#if kind === 'app'}
  {#if one}
    {@const p = purpose(one)}
    <a bind:clientWidth={oneWidth} bind:clientHeight={oneHeight} class="ap-one is-{look}" data-app={one.id} href={one.launchUrl} {target} {rel} title={look === 'tile' ? one.name : undefined} onclick={() => onlaunch?.(one.id)}>
      <AppLogo app={one} size={oneLogo} />
      <span class="ap-text">
        <strong>{one.name}</strong>
        {#if look === 'card'}<span>{p.what || one.description || hostOf(one.launchUrl)}</span>{/if}
        {#if trouble(one)}<em class:is-bad={health[one.id]?.state === 'down'}>{trouble(one)}</em>{/if}
      </span>
    </a>
  {:else}
    <State text={config.app ? 'This app is no longer available to you.' : 'No app chosen yet.'} action="Choose an app" onclick={onsetup} />
  {/if}
{:else if kind === 'apps'}
  {#if !chosen.length}
    {#if source === 'favorites'}<State text="Star an app to see it here." />{:else if source === 'recent'}<State text="Apps you open show up here." />{:else}<State text={list<string>(config, 'apps').length ? 'These apps are no longer available to you.' : 'No app chosen yet.'} action="Choose apps" onclick={onsetup} />{/if}
  {:else if look === 'list'}
    <ul class="w-list is-tight">
      {#each chosen as a (a.id)}
        <li><a class="w-row" data-app={a.id} href={a.launchUrl} {target} {rel} onclick={() => onlaunch?.(a.id)}><AppLogo app={a} size={30} /><span class="w-name">{a.name}</span>{#if trouble(a)}<em class:is-bad={health[a.id]?.state === 'down'}>{trouble(a)}</em>{/if}</a></li>
      {/each}
    </ul>
  {:else}
    {@render logos(chosen, false)}
  {/if}
{:else if kind === 'links'}
  {#if !links.length}
    <State text="No links yet." action="Add links" onclick={onsetup} />
  {:else if look === 'icons'}
    <ul class="ap-logos">
      {#each links as l, i (i)}
        <li><a href={l.href} {target} {rel} title={hostOf(l.href)}><LogoImage sources={pictureOf(l.href)} size={24} box={44} radius={12} icon="globe" /><span class="ap-name">{l.title || hostOf(l.href)}</span></a></li>
      {/each}
    </ul>
  {:else}
    <ul class="w-list is-tight">
      {#each links as l, i (i)}
        <li><a class="w-row" href={l.href} {target} {rel}><LogoImage sources={pictureOf(l.href)} size={18} box={18} icon="globe" /><span class="w-name">{l.title || hostOf(l.href)}</span>{#if l.title}<span class="w-side">{hostOf(l.href)}</span>{/if}</a></li>
      {/each}
    </ul>
  {/if}
{:else if !watched.length}
  <State text="No app is being checked." />
{:else if look === 'icons'}
  {@render logos(ordered, true)}
{:else if look === 'list'}
  <ul class="w-list is-tight">
    {#each ordered as a (a.id)}
      <li><a class="w-row" data-app={a.id} href={a.launchUrl} {target} {rel} onclick={() => onlaunch?.(a.id)}><AppLogo app={a} size={30} /><span class="w-name">{a.name}</span>{#if trouble(a)}<em class:is-bad={health[a.id]?.state === 'down'}>{trouble(a)}</em>{:else}<span class="w-side">{stateOf(a)}</span>{/if}</a></li>
    {/each}
  </ul>
{:else}
  <div class="ap-sum">
    <p class="w-big">{working.length}<small>of {watched.length} working</small></p>
    {#if troubled.length}
      <ul class="w-list">
        {#each troubled as a (a.id)}
          <li><a class="w-row" data-app={a.id} href={a.launchUrl} {target} {rel}><span class="w-name">{a.name}</span><em class:is-bad={health[a.id]?.state === 'down'}>{trouble(a)}</em></a></li>
        {/each}
      </ul>
    {:else}
      <p class="ap-fine">{waiting ? `Waiting for ${waiting} ${waiting === 1 ? 'check' : 'checks'}.` : 'Nothing needs your attention.'}</p>
    {/if}
  </div>
{/if}

<style>
  em { flex: none; font-size: 13px; font-style: normal; color: var(--warning); }
  em.is-bad { color: var(--danger); }
  .ap-logos { list-style: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(72px, 1fr)); align-content: start; gap: var(--space-1); height: 100%; margin: 0; padding: 0; overflow: auto; }
  .ap-logos a { display: flex; flex-direction: column; align-items: center; gap: var(--space-2); padding: var(--space-2) var(--space-1); border-radius: var(--radius-md); color: var(--ink); text-decoration: none; }
  .ap-logos a:hover { background: var(--hover); }
  .ap-logos a:focus-visible, .ap-one:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  .ap-name { max-width: 100%; font-size: 13px; line-height: 16px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ap-logo { position: relative; display: grid; }
  .ap-logo.is-off :global(.al) { opacity: 0.55; }
  .ap-sign { position: absolute; right: -5px; bottom: -5px; display: grid; place-items: center; width: 18px; height: 18px; border-radius: 50%; background: var(--warning); box-shadow: 0 0 0 2px var(--bg-100); color: var(--bg-100); font-size: 12px; line-height: 1; font-weight: 700; }
  .ap-sign.is-bad { background: var(--danger); }
  .ap-one { container-type: size; display: flex; align-items: center; gap: var(--space-3); height: 100%; border-radius: var(--radius-md); color: var(--ink); text-decoration: none; }
  .ap-one.is-tile { flex-direction: column; justify-content: center; gap: var(--space-2); }
  .ap-one.is-card { align-items: flex-start; }
  .ap-text { display: flex; flex-direction: column; min-width: 0; max-width: 100%; font-size: 14px; line-height: 20px; }
  .ap-text strong { font-weight: 500; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .is-tile .ap-text { align-items: center; font-size: clamp(14px, 8cqh, 18px); line-height: 1.43; }
  .is-card .ap-text strong { font-size: 16px; line-height: 22px; font-weight: 600; }
  .is-card .ap-text span { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 3; line-clamp: 3; overflow: hidden; color: var(--ink-muted); }
  @container (max-height: 86px) { .is-tile .ap-text { display: none; } }
  @container (max-width: 64px) { .is-tile .ap-text { display: none; } }
  .ap-sum { display: flex; flex-direction: column; gap: var(--space-2); height: 100%; min-height: 0; }
  .ap-fine { margin: 0; font-size: 14px; line-height: 20px; color: var(--ink-muted); }
</style>
