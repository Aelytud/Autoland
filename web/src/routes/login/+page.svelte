<script lang="ts">
  import { LoginPage } from '@aelytud/kronos-ui';
  import { session } from '$lib/state/session.svelte.js';
</script>

<LoginPage {session} appName="Autoland" logo="/logo.svg" art="orbit" tagline="Every app in the homelab, in one place." />