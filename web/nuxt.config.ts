export default defineNuxtConfig({
  extends: ['@aelytud/kronos/nuxt'],
  compatibilityDate: '2025-07-15',
  future: {
    compatibilityVersion: 4
  },
  ssr: false,
  css: ['~/assets/css/autoland.css'],
  typescript: {
    strict: true
  },
  runtimeConfig: {
    apiProxyTarget: 'http://127.0.0.1:8080',
    public: {
      apiBase: '/api/v1'
    }
  },
  app: {
    head: {
      title: 'Autoland',
      meta: [
        { name: 'viewport', content: 'width=device-width, initial-scale=1' },
        {
          name: 'description',
          content: 'Zero-database Kubernetes-native application portal powered by Authentik'
        }
      ]
    }
  },
  devtools: { enabled: false },
  telemetry: false
})
