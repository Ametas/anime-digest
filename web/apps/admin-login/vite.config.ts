import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// Порт dev-сервера свой у каждого приложения; `/api` в dev идёт в локальный api, как это делает Caddy в проде.
export default defineConfig({
  plugins: [react()],
  server: {
    host: '127.0.0.1',
    port: 5175,
    proxy: { '/api': { target: 'http://127.0.0.1:8080', rewrite: (path) => path.replace(/^\/api/, '') } },
  },
  // Страница живёт под `/login/` на хосте админки: её файлы (в отличие от файлов админки) отдаются без проверки сессии, поэтому у них свой префикс.
  base: '/login/',
  build: { sourcemap: false, outDir: 'dist/login', emptyOutDir: true },
  test: { environment: 'jsdom', globals: true, setupFiles: ['./src/test-setup.ts'], css: false },
});
