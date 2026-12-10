import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { homedir } from 'node:os';

// In the browser (no Tauri) the fake backend reads the real dummy covers through Vite's /@fs.
const covers = (process.env.LPZ_CONFIG_DIR || homedir() + '/.config/launcher-pizdos') + '/covers';
export default defineConfig({
  base: './',
  plugins: [svelte()],
  define: { __DEV_COVERS__: JSON.stringify(covers) },
  build: { outDir: 'dist', assetsInlineLimit: 0 },
  server: { port: 5174, strictPort: true, fs: { allow: ['.', covers] } },
});
