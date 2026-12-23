<script lang="ts">
  import { onNavigate } from '$app/navigation';
  import { keyboardActions, installKeyNav, pageTransition } from '@aelytud/kronos-ui';
  import '../app.css';
  import { horizon } from '$lib/constellation.js';
  import { untrack, type Snippet } from 'svelte';
  import { page } from '$app/state';
  import {
    AsciiLayer,
    AccountPanel,
    ToastViewport,
    initKronosTheme,
    type MenuItem
  } from '@aelytud/kronos-ui';
  import { session } from '$lib/state/session.svelte.js';
  import { bootstrapPortal, closeSse, getSettings } from '$lib/state/portal.svelte.js';

  /*
   * Autoland is a start page, not an admin console: no sidebar, no status line, no breadcrumbs.
   * A slim bar with the name on the left and the person on the right, and the page on a sheet
   * with softly rounded corners.
   */
  interface Props {
    children: Snippet;
  }
  let { children }: Props = $props();

  const onLogin = $derived(page.url.pathname.startsWith('/login'));
  const settings = $derived(getSettings());

  /** The name stays Autoland; the domain behind it says whose homelab this is (autoland.example.com -> example.com). */
  const domain = $derived.by(() => {
    const host = page.url.hostname;
    if (!host || host === 'localhost' || /^[\d.]+$|:/.test(host)) return host;
    const parts = host.split('.');
    return parts.length > 2 ? parts.slice(1).join('.') : host;
  });

  $effect(() => {
    untrack(() => initKronosTheme());
  });

  // Anonymous users are sent to /login by the API client (401 handler).
  $effect(() => {
    if (onLogin) return;
    // Only entering or leaving the portal should restart the subscription.
    void untrack(bootstrapPortal);
    return () => closeSse();
  });

  const accountMenu = $derived<MenuItem[]>([
    ...(settings?.portal.authentikUserSettingsUrl ? [{ label: 'Account settings', hint: 'Authentik', onSelect: () => window.open(settings?.portal.authentikUserSettingsUrl ?? '', '_blank', 'noopener,noreferrer') }] : []),
    ...(settings?.portal.authentikAdminUrl ? [{ label: 'Authentik admin', hint: 'Authentik', onSelect: () => window.open(settings?.portal.authentikAdminUrl ?? '', '_blank', 'noopener,noreferrer') }] : []),
    ...(session.canViewAccess ? [{ label: 'Access & groups', onSelect: () => (window.location.href = '/access') }] : []),
    ...(session.user && session.user.method !== 'dev' ? [{ separator: true }, { label: 'Sign out', onSelect: () => void session.logout() }] : [])
  ]);

  $effect(() => keyboardActions([
    ['F', 'Toggle favorite on focused app'],
    ['C or /', 'Search apps'],
    ['R', 'Refresh apps']
  ], ['c']));
  $effect(() => installKeyNav({ wasd: true, when: () => !document.activeElement?.closest('iframe, [data-nav=off], .xterm, .cm-editor'), onQuit: () => { if (location.pathname !== '/') history.back(); } }));

  // Pages rise in softly instead of popping (kit motion helper).
  onNavigate(pageTransition);
</script>

<svelte:head>
  <title>{domain ? `Autoland · ${domain}` : 'Autoland'}</title>
</svelte:head>

{#if onLogin}
  {@render children()}
{:else}
  <div class="al-frame">
    <div class="al-sheet">
      <div class="al-ground" aria-hidden="true"><AsciiLayer variant={horizon} cell={11} strength={0.4} /></div>
      <header class="al-top">
        <a class="al-brand" href="/">
          <img src="/logo.svg" alt="" width="32" height="32" />
          <span>Autoland</span>
          {#if domain}<span class="al-domain">{domain}</span>{/if}
        </a>
        <div class="al-top-right">
          <AccountPanel placement="topbar" name={session.user?.displayName ?? session.user?.username ?? 'Signed in'} email={session.user?.email ?? undefined} items={accountMenu} />
        </div>
      </header>
      <main class="al-content">
        {@render children()}
      </main>
    </div>
  </div>
  <ToastViewport />
{/if}

<style>
  .al-frame {
    --al-frame: color-mix(in srgb, var(--bg-000) 72%, black);
    position: fixed;
    inset: 0;
    padding: var(--space-1);
    background: var(--al-frame);
  }
  :global([data-theme='light']) .al-frame { --al-frame: color-mix(in srgb, var(--bg-000) 94%, var(--ink)); }
  .al-sheet { position: relative; isolation: isolate; display: flex; flex-direction: column; height: 100%; border-radius: var(--radius-lg); background: var(--bg-000); box-shadow: 0 0 0 1px var(--line-strong); overflow: hidden; }
  .al-ground { position: absolute; inset: auto 0 0; height: 56%; z-index: 0; pointer-events: none; -webkit-mask-image: linear-gradient(to top, black 0%, black 42%, transparent 100%); mask-image: linear-gradient(to top, black 0%, black 42%, transparent 100%); }
  .al-top { position: relative; z-index: 2; display: flex; align-items: center; justify-content: space-between; height: 52px; flex: none; padding: 0 var(--space-4) 0 var(--space-5); }
  .al-brand { display: inline-flex; align-items: center; gap: var(--space-3); color: var(--ink); font-size: 15px; line-height: 20px; font-weight: 600; text-decoration: none; border-radius: var(--radius-sm); }
  .al-brand:focus-visible { outline: 2px solid var(--focus); outline-offset: 4px; }
  .al-brand img { border-radius: var(--radius-md); }
  .al-domain { margin-left: calc(var(--space-1) * -1); font-weight: 400; color: var(--ink-subtle); }
  .al-domain::before { content: '·'; margin-right: var(--space-2); color: var(--ink-subtle); }
  .al-top-right { display: flex; align-items: center; gap: var(--space-2); }
  .al-content { position: relative; z-index: 1; flex: 1; min-height: 0; overflow: auto; }
</style>
