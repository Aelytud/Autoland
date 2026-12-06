<script lang="ts">
  import {
    Callout,
    PageHeader,
    Section,
    ThemePicker,
    getKronosTheme,
    pushToast
  } from '@aelytud/kronos-ui';
  import { getSettings } from '$lib/state/portal.svelte.js';

  const settings = $derived(getSettings());
  const active = $derived(getKronosTheme());
</script>

<div class="u-main-col">
  <PageHeader
    breadcrumbs={[{ label: 'Preferences' }, { label: 'Appearance' }]}
    title="Appearance"
    description="Select a Kronos theme shared across Keto, Autoland, Halcyon, and Homemanager."
  />

  <div class="u-main-body">
    <Section title="Theme" aside="Active: {active}">
      <ThemePicker
        onchange={(id) =>
          pushToast({
            title: `Theme switched to ${id}`,
            tone: 'success'
          })}
      />
    </Section>

    {#if settings?.portal.authentikUserSettingsUrl || settings?.portal.authentikAdminUrl}
      <Section title="Authentik">
        <div style="display: flex; gap: 8px; flex-wrap: wrap">
          {#if settings.portal.authentikUserSettingsUrl}
            <a
              href={settings.portal.authentikUserSettingsUrl}
              target="_blank"
              rel="noopener noreferrer"
              class="u-btn u-btn-secondary u-btn-sm"
              style="text-decoration: none"
            >
              Authentik user settings
            </a>
          {/if}
          {#if settings.portal.authentikAdminUrl}
            <a
              href={settings.portal.authentikAdminUrl}
              target="_blank"
              rel="noopener noreferrer"
              class="u-btn u-btn-secondary u-btn-sm"
              style="text-decoration: none"
            >
              Authentik admin console
            </a>
          {/if}
        </div>
      </Section>
    {/if}

    <Callout tone="info" word="Cross-app sync">
      Selected themes are stored in <b>aelytud_theme</b> so all Aelytud applications follow your preference automatically.
    </Callout>
  </div>
</div>
