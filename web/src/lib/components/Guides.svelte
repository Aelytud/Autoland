<script lang="ts">
  import { Badge, Icon } from '@aelytud/kronos-ui';
  import type { Surface } from '$lib/home.js';
  import type { Purpose } from '$lib/purposes.js';
  import { recordLaunch } from '$lib/state/portal.svelte.js';
  import type { GuideEntry, PortalApp } from '$lib/types/portal.js';
  import AppLogo from './AppLogo.svelte';

  /** "Where does it go?": what admins wrote for a group, then the places every app names itself. */
  interface Props {
    guides: GuideEntry[];
    places?: { app: PortalApp; purpose: Purpose }[];
    apps: PortalApp[];
    surface: Surface;
    target?: string;
    /** Admins see who a guide is for. */
    showsGroups?: boolean;
  }
  let { guides, places = [], apps, surface, target, showsGroups = false }: Props = $props();

  const rows = $derived([
    ...guides.map((g) => {
      const app = g.appSlug ? apps.find((a) => a.slug.toLowerCase() === g.appSlug!.toLowerCase()) : undefined;
      const href = app?.launchUrl ?? g.url;
      return { key: g.id, what: g.title, more: g.description ?? '', badge: g.badge, groups: showsGroups ? g.groups.join(', ') : '', to: g.destinationName, app, href };
    }),
    ...places.map(({ app, purpose }) => ({ key: `app ${app.id}`, what: purpose.put ?? '', more: '', badge: null, groups: '', to: app.name, app, href: app.launchUrl }))
  ]);
</script>

<ul class="gu sf is-{surface}">
  {#each rows as r (r.key)}
    <li>
      <span class="gu-what">
        <span>{r.what}{#if r.badge}<Badge tone="neutral">{r.badge}</Badge>{/if}</span>
        {#if r.more}<span class="gu-more">{r.more}</span>{/if}
        {#if r.groups}<span class="gu-more">For {r.groups}</span>{/if}
      </span>
      {#if r.href}
        <a data-app={r.app?.id} href={r.href} {target} rel={target ? 'noopener noreferrer' : undefined} onclick={() => r.app && recordLaunch(r.app.id)}>
          {#if r.app}<AppLogo app={r.app} size={30} />{:else}<span class="gu-icon"><Icon name="arrow-up-right" size={14} /></span>{/if}
          <span>{r.to}{#if r.app && r.app.name !== r.to}<em>{r.app.name}</em>{/if}</span>
        </a>
      {:else}
        <span class="gu-to">{r.to}</span>
      {/if}
    </li>
  {/each}
</ul>

<style>
  .gu { list-style: none; margin: 0; padding: 0; font-size: 14px; line-height: 20px; }
  li { display: grid; grid-template-columns: minmax(0, 3fr) minmax(0, 2fr); align-items: center; gap: var(--space-1) var(--space-4); min-height: 52px; padding: var(--space-2) var(--space-2) var(--space-2) var(--space-4); }
  li + li { border-top: 1px solid var(--line); }
  .gu-what { display: flex; flex-direction: column; min-width: 0; }
  .gu-what > span:first-child { display: flex; flex-wrap: wrap; align-items: center; gap: var(--space-1) var(--space-2); }
  .gu-more { font-size: 13px; line-height: 18px; color: var(--ink-muted); }
  a, .gu-to { display: flex; align-items: center; gap: var(--space-3); min-width: 0; padding: var(--space-1) var(--space-2); border-radius: var(--radius-md); color: var(--ink); font-weight: 500; text-decoration: none; }
  a:hover { background: var(--hover); }
  a:focus-visible { outline: 2px solid var(--focus); outline-offset: -2px; }
  a > span:last-child { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  em { margin-left: var(--space-2); font-size: 13px; font-style: normal; font-weight: 400; color: var(--ink-muted); }
  .gu-icon { display: grid; place-items: center; flex: none; width: 30px; height: 30px; border-radius: var(--radius-md); background: var(--bg-100); box-shadow: inset 0 0 0 1px var(--line-strong); }
  @media (max-width: 640px) {
    li { grid-template-columns: minmax(0, 1fr); padding: var(--space-3) var(--space-4); }
    a { margin-left: calc(-1 * var(--space-2)); }
  }
</style>
