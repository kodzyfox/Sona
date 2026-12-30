import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  clearScreen: false,
  server: { watch: { ignored: ['**/src-tauri/**', '**/.local/**'] } },
  build: { target: ['es2022', 'safari16'] },
});
