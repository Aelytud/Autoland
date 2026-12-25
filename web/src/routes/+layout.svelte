<script lang="ts">
  import { onNavigate } from '$app/navigation';
  import { keyboardActions, installKeyNav, pageTransition } from '@aelytud/kronos-ui';
  import '../app.css';
  import { horizon } from '$lib/constellation.js';
  import { untrack, type Snippet } from 'svelte';
  import { page } from '$app/state';
  import {
    AsciiLayer,
    LauncherFrame,
    ToastViewport,
    initKronosTheme,
    type MenuItem
  } from '@aelytud/kronos-ui';
  import Background, { hasBackground } from '$lib/components/Background.svelte';
  import { flushHome, home } from '$lib/state/home.svelte.js';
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

<svelte:window onpagehide={flushHome} />
<svelte:head>
  <title>{domain ? `Autoland · ${domain}` : 'Autoland'}</title>
</svelte:head>

{#if onLogin}
  {@render children()}
{:else}
  {#snippet ground()}<AsciiLayer variant={horizon} cell={11} strength={0.28} drift />{/snippet}
  {#snippet backdrop()}<Background background={home.pageBackground} isPage />{/snippet}
  {@const isHome = page.url.pathname === '/'}
  {@const isPageWide = isHome && hasBackground(home.pageBackground)}
  <LauncherFrame name="Autoland" sub={domain} principal={session.user} accountItems={accountMenu} groundHeight="56%" ground={isHome && home.hasGround && !isPageWide ? ground : undefined} backdrop={isPageWide ? backdrop : undefined}>
    {@render children()}
  </LauncherFrame>
  <ToastViewport />
{/if}
