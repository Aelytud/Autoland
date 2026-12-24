import adapter from '@sveltejs/adapter-static';
import { kronosCsp } from '@aelytud/kronos-ui/csp';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';

/** @type {import('@sveltejs/kit').Config} */
const config = {
  preprocess: vitePreprocess(),
  kit: {
    adapter: adapter({ fallback: 'index.html' }),
    // Hashes SvelteKit's inline bootstrap into a <meta> CSP; nginx adds frame-ancestors etc.
    csp: kronosCsp({
      // App logos: the dashboard-icons set on jsDelivr, and each app's own favicon on any host.
      'img-src': ['https:'],
      // widgets.keto.mode = browser_direct fetches from a public or LAN Keto.
      'connect-src': ['https:', 'http:']
    })
  }
};

export default config;
