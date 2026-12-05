import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// Порт dev-сервера свой у каждого приложения; `/api` в dev идёт в локальный api, как это делает Caddy в проде.
export default defineConfig({
  // Админка отдаётся тем же хостом, что и сайт, под `/admin/` (deploy/Caddyfile): ресурсы и маршруты считаются от этого пути.
  base: '/admin/',
  plugins: [react()],
  server: {
    host: '127.0.0.1',
    port: 5174,
    proxy: { '/api': { target: 'http://127.0.0.1:8080', rewrite: (path) => path.replace(/^\/api/, '') } },
  },
  // Шрифты и картинки только файлами, как у сайта: CSP без data: в font-src (docs/web-design.md, §6.5). Иначе маленькие шрифты молча не грузились.
  build: { sourcemap: false, assetsInlineLimit: 0 },
  test: { environment: 'jsdom', globals: true, setupFiles: ['./src/test-setup.ts'], css: false },
});
