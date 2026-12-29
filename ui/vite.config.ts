import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// Two pages come out of here: the window on the computer and the page the
// phone opens. "demo" is the window with made-up data, for a browser.
export default defineConfig(({ mode }) => {
  const phone = mode === 'phone'
  return {
    plugins: [svelte()],
    clearScreen: false,
    // the phone finds the page under a secret address
    base: phone ? './' : '/',
    publicDir: phone ? 'public-phone' : false,
    server: { port: 5198, strictPort: true },
    define: { __DEMO__: JSON.stringify(mode === 'demo'), __VERSION__: JSON.stringify(process.env.npm_package_version ?? '') },
    build: {
      target: phone ? ['safari15', 'chrome100'] : 'chrome111',
      outDir: phone ? 'dist-phone' : mode === 'demo' ? 'dist-demo' : 'dist',
      emptyOutDir: true,
      assetsInlineLimit: 0,
      modulePreload: { polyfill: false },
      rollupOptions: { input: phone ? 'phone.html' : 'index.html' },
    },
  }
})
