<script lang="ts">
  import { AccessManager, PageHeader } from '@aelytud/kronos-ui';
  import { api } from '$lib/api/client.js';
  import { session } from '$lib/state/session.svelte.js';
</script>

<div class="u-main-col">
  <PageHeader
    breadcrumbs={[{ label: 'Autoland' }, { label: 'Access' }]}
    title="Access & permissions"
    description="Assign Authentik groups (grp-autoland-*) to portal access permissions."
  />

  <div class="u-main-body">
    <AccessManager {api} canManage={session.canManageAccess} />
  </div>
</div>
