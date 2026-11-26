import { defineConfig } from 'vite';

// Tauri expects a fixed port in dev and serves the built `dist` folder in production.
export default defineConfig({
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: '127.0.0.1' },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    target: 'es2021',
    outDir: 'dist',
    minify: 'esbuild',
    sourcemap: false,
  },
});
