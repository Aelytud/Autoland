<script lang="ts">
  import { AccessManager, Callout, PageHeader } from '@aelytud/kronos-ui';
  import { api } from '$lib/api/client.js';
  import { getSettings } from '$lib/state/portal.svelte.js';
  import { session } from '$lib/state/session.svelte.js';

  const settings = $derived(getSettings());
  let persistenceDegraded = $state(false);

  $effect(() => {
    if (!session.loaded || !session.canViewAccess) return;
    let cancelled = false;
    void api
      .get<{ persistenceDegraded?: boolean }>('/rbac/groups')
      .then((res) => {
        if (!cancelled) {
          persistenceDegraded = Boolean(res.persistenceDegraded);
        }
      })
      .catch(() => {
        // AccessManager surfaces any load error directly.
      });
    return () => {
      cancelled = true;
    };
  });
</script>

<div class="u-main-col">
  <PageHeader
    breadcrumbs={[{ label: 'Autoland', href: '/' }, { label: 'Access' }]}
    title="Access & permissions"
    description="Assign Authentik groups (grp-autoland-*) to portal access permissions."
  />

  <div class="u-main-body">
    {#if session.loaded && session.user && !session.canViewAccess}
      <Callout tone="warning" word="Access">You do not have permission to view access settings.</Callout>
    {:else}
      {#if persistenceDegraded}
        <div class="al-access-notice">
          <Callout tone="warning" word="Read-only">
            The RBAC store is currently degraded and read-only. Changes cannot be saved until persistent storage is restored.
          </Callout>
        </div>
      {:else if settings && settings.rbacPersistent === false}
        <div class="al-access-notice">
          <Callout tone="info" word="In-memory store">
            No persistent RBAC store path is configured on the server. Changes apply immediately but will be lost on server restart.
          </Callout>
        </div>
      {/if}
      <AccessManager {api} canManage={session.canManageAccess && !persistenceDegraded} />
    {/if}
  </div>
</div>

<style>
  .al-access-notice {
    margin-bottom: 16px;
  }
</style>
