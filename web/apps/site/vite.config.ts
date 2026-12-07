import { resolve } from 'node:path';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// Порт dev-сервера свой у каждого приложения; `/api` в dev идёт в локальный api, как это делает Caddy в проде.
// Две точки входа: приложение (`index.html`) и страница входа (`login.html`, свой CSP ради виджета Telegram).
export default defineConfig({
  plugins: [react()],
  // Номер сборки сайта: входит в адрес подгружаемого модуля админки, поэтому после выкладки браузер и промежуточные кеши не отдают прежний `embed.js`
  define: { __SITE_BUILD__: JSON.stringify(process.env.VITEST ? 'test' : Date.now().toString(36)) },
  server: {
    host: '127.0.0.1',
    port: 5173,
    proxy: { '/api': { target: 'http://127.0.0.1:8080', rewrite: (path) => path.replace(/^\/api/, '') } },
  },
  build: {
    sourcemap: false,
    // Шрифты и картинки только файлами: CSP без data: в font-src (docs/web-design.md, §6.5).
    assetsInlineLimit: 0,
    rollupOptions: { input: { main: resolve(import.meta.dirname, 'index.html'), login: resolve(import.meta.dirname, 'login.html') } },
  },
  test: { environment: 'jsdom', globals: true, setupFiles: ['./src/test-setup.ts'], css: false },
});
