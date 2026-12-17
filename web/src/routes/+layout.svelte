<script lang="ts">
  import { onNavigate } from '$app/navigation';
  import { keyboardActions, installKeyNav, pageTransition } from '@aelytud/kronos-ui';
  import '../app.css';
  import { untrack, type Snippet } from 'svelte';
  import { page } from '$app/state';
  import {
    Dropdown,
    Icon,
    ToastViewport,
    getKronosTheme,
    initKronosTheme,
    toggleLightDark,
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
  const dark = $derived(getKronosTheme() !== 'light');

  /** The name stays Autoland; the domain behind it says whose homelab this is (autoland.example.com -> example.com). */
  const domain = $derived.by(() => {
    const host = page.url.hostname;
    if (!host || host === 'localhost' || /^[\d.]+$|:/.test(host)) return host;
    const parts = host.split('.');
    return parts.length > 2 ? parts.slice(1).join('.') : host;
  });

  $effect(() => {
    initKronosTheme();
  });

  // Anonymous users are sent to /login by the API client (401 handler).
  $effect(() => {
    if (onLogin) return;
    // Only entering or leaving the portal should restart the subscription.
    void untrack(bootstrapPortal);
    return () => closeSse();
  });

  const initials = $derived(
    (session.user?.displayName ?? session.user?.username ?? '?')
      .split(/\s+/)
      .map((w) => w[0])
      .join('')
      .slice(0, 2)
      .toUpperCase()
  );

  const accountMenu = $derived<MenuItem[]>([
    { heading: session.user?.displayName ?? session.user?.username ?? 'Signed in' },
    ...(settings?.portal.authentikUserSettingsUrl ? [{ label: 'Account settings', hint: 'Authentik', onSelect: () => window.open(settings?.portal.authentikUserSettingsUrl ?? '', '_blank', 'noopener,noreferrer') }] : []),
    ...(settings?.portal.authentikAdminUrl ? [{ label: 'Authentik admin', hint: 'Authentik', onSelect: () => window.open(settings?.portal.authentikAdminUrl ?? '', '_blank', 'noopener,noreferrer') }] : []),
    ...(session.canViewAccess ? [{ label: 'Who can see which apps', onSelect: () => (window.location.href = '/access') }] : []),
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
      <header class="al-top">
        <a class="al-brand" href="/">
          <img src="/logo.svg" alt="" width="32" height="32" />
          <span>Autoland</span>
          {#if domain}<span class="al-domain">{domain}</span>{/if}
        </a>
        <div class="al-top-right">
          <button type="button" class="al-icon-btn" aria-label={dark ? 'Use light theme' : 'Use dark theme'} title={dark ? 'Light theme' : 'Dark theme'} onclick={() => toggleLightDark()}>
            <Icon name={dark ? 'sun' : 'moon'} size={16} />
          </button>
          <Dropdown items={accountMenu} align="end">
            {#snippet trigger({ toggle, open })}
              <button type="button" class="al-avatar" aria-label="Account" aria-expanded={open} onclick={toggle}>{initials}</button>
            {/snippet}
          </Dropdown>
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
    padding: 6px;
    background: var(--al-frame);
  }
  :global([data-theme='light']) .al-frame { --al-frame: color-mix(in srgb, var(--bg-000) 94%, var(--ink)); }
  .al-sheet { display: flex; flex-direction: column; height: 100%; border-radius: 12px; background: var(--bg-000); box-shadow: 0 0 0 1px var(--line-strong); overflow: hidden; }
  .al-top { display: flex; align-items: center; justify-content: space-between; height: 52px; flex: none; padding: 0 14px 0 18px; }
  .al-brand { display: inline-flex; align-items: center; gap: 12px; color: var(--ink); font-size: 15px; line-height: 20px; font-weight: 600; text-decoration: none; border-radius: var(--radius-sm); }
  .al-brand:focus-visible { outline: 2px solid var(--focus); outline-offset: 4px; }
  .al-brand img { border-radius: 6px; }
  .al-domain { margin-left: -4px; font-weight: 400; color: var(--ink-subtle); }
  .al-domain::before { content: '·'; margin-right: 8px; color: var(--ink-subtle); }
  .al-top-right { display: flex; align-items: center; gap: 6px; }
  .al-icon-btn { display: grid; place-items: center; width: 32px; height: 32px; border: 0; border-radius: var(--radius-md); background: none; color: var(--ink-muted); cursor: pointer; }
  .al-icon-btn:hover { background: var(--bg-200); color: var(--ink); }
  .al-icon-btn:focus-visible, .al-avatar:focus-visible { outline: 2px solid var(--focus); outline-offset: 2px; }
  .al-avatar { display: grid; place-items: center; width: 30px; height: 30px; border: 0; border-radius: 50%; background: var(--bg-200); box-shadow: inset 0 0 0 1px var(--line-strong); color: var(--ink); font: inherit; font-size: 12px; font-weight: 600; cursor: pointer; }
  .al-content { flex: 1; min-height: 0; overflow: auto; }
</style>
