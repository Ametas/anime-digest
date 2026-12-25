import { alias } from '@anime-hub/config/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

// Порт dev-сервера свой у каждого приложения; `/api` в dev идёт в локальный api, как это делает Caddy в проде.
export default defineConfig({
  // Админка отдаётся тем же хостом, что и сайт, под `/admin/` (deploy/Caddyfile): ресурсы и маршруты считаются от этого пути.
  base: '/admin/',
  plugins: [react()],
  resolve: { alias },
  // Номер сборки: адрес `admin.css` в встроенном виде меняется с каждой выкладкой (см. `embed.tsx`)
  define: { __ADMIN_BUILD__: JSON.stringify(Date.now().toString(36)) },
  server: {
    host: '127.0.0.1',
    port: 5174,
    proxy: { '/api': { target: 'http://127.0.0.1:8080', rewrite: (path) => path.replace(/^\/api/, '') } },
  },
  // Шрифты и картинки только файлами, как у сайта: CSP без data: в font-src (docs/web-design.md, §6.5). Иначе маленькие шрифты молча не грузились.
  // Два входа: страница `/admin/` и модуль `embed.js` для оболочки сайта (`mountAdmin`). Имя модуля фиксировано (его знает сайт; Caddy не кеширует
  // файлы вне `assets/`), стили — одним файлом `admin.css` (так их подключает и страница, и встроенный вид), остальное с хешами.
  build: {
    sourcemap: false,
    assetsInlineLimit: 0,
    cssCodeSplit: false,
    rollupOptions: {
      input: { index: 'index.html', embed: 'src/embed.tsx' },
      output: {
        entryFileNames: (chunk) => (chunk.name === 'embed' ? 'embed.js' : 'assets/[name]-[hash].js'),
        assetFileNames: (asset) => (asset.names.some((n) => n.endsWith('.css')) ? 'admin.css' : 'assets/[name]-[hash][extname]'),
      },
      // `embed` экспортирует `mountAdmin`: без этого Rollup посчитает вход без побочных эффектов и выбросит экспорт
      preserveEntrySignatures: 'exports-only',
    },
  },
  test: { environment: 'jsdom', globals: true, setupFiles: ['./src/test-setup.ts'], css: false },
});
