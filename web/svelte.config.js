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
      // App logos (the dashboard-icons set on jsDelivr, each app's own favicon), pictures by address
      // and those of news feeds.
      'img-src': ['https:'],
      // Widgets read Halcyon, Homemanager, Acheron and Keto with the person's own session there.
      'connect-src': ['https:', 'http:'],
      // The widget "Web page".
      'frame-src': ['https:', 'http:']
    })
  }
};

export default config;
