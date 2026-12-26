import { existsSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { alias } from '@anime-hub/config/vite';
import react from '@vitejs/plugin-react';
import { searchForWorkspaceRoot } from 'vite';
import { defineConfig } from 'vitest/config';

// Порт dev-сервера свой у каждого приложения; `/api` в dev идёт в локальный api, как это делает Caddy в проде.
// Две точки входа: приложение (`index.html`) и страница входа (`login.html`, свой CSP ради виджета Telegram).
// Контуры маскотов — общая библиотека вне `web/` (её же берёт бот дайджеста). Без неё `import.meta.glob` молча вернёт пустой список
// и сайт соберётся без маскотов (так уже было в Docker-сборке), поэтому сборка без контуров падает.
const MASCOTS_DIR = resolve(import.meta.dirname, '../../../libs/go/mascots');
const mascotsGuard = {
  name: 'mascots-guard',
  buildStart() {
    const ok = [MASCOTS_DIR, resolve(MASCOTS_DIR, 'poses')].every((dir) => existsSync(dir) && readdirSync(dir).some((f) => f.endsWith('.webp'))) && existsSync(resolve(MASCOTS_DIR, 'eyes.json'));
    if (!ok) throw new Error(`mascots-guard: нет контуров маскотов в ${MASCOTS_DIR} (в Docker-сборку их копирует deploy/proxy.Dockerfile)`);
  },
};

export default defineConfig({
  plugins: [react(), mascotsGuard],
  resolve: { alias },
  // Номер сборки сайта: входит в адрес подгружаемого модуля админки, поэтому после выкладки браузер и промежуточные кеши не отдают прежний `embed.js`
  define: { __SITE_BUILD__: JSON.stringify(process.env.VITEST ? 'test' : Date.now().toString(36)) },
  server: {
    host: '127.0.0.1',
    port: 5173,
    proxy: { '/api': { target: 'http://127.0.0.1:8080', rewrite: (path) => path.replace(/^\/api/, '') } },
    // контуры маскотов лежат в общей библиотеке вне `web/` (их же берёт бот дайджеста): dev-серверу разрешаем читать только её
    fs: { allow: [searchForWorkspaceRoot(process.cwd()), MASCOTS_DIR] },
  },
  build: {
    sourcemap: false,
    // Шрифты и картинки только файлами: CSP без data: в font-src (docs/web-design.md, §6.5).
    assetsInlineLimit: 0,
    rolldownOptions: {
      output: {
        codeSplitting: {
          // Отделяем стабильные зависимости. В общие файлы входят только начальные модули,
          // иначе, например, Select и код шторки загрузятся даже на главной.
          groups: [
            { name: 'vendor-react', test: /node_modules\/(react|react-dom|scheduler)\// },
            { name: 'vendor-router', test: /node_modules\/react-router\// },
            { name: 'vendor-i18n', test: /node_modules\/(i18next|react-i18next)\// },
            { name: 'vendor-query', test: /node_modules\/@tanstack\//, tags: ['$initial'] },
            { name: 'vendor-common', test: /node_modules\//, tags: ['$initial'] },
            { name: 'shared', test: /packages\//, tags: ['$initial'] },
            { name: 'catalog-ui', test: /packages\/ui\/src\/primitives\/(Cover|ExternalLink|Chip|Progress)\// },
          ],
        },
      },
      input: { main: resolve(import.meta.dirname, 'index.html'), login: resolve(import.meta.dirname, 'login.html') },
    },
  },
  test: { environment: 'jsdom', globals: true, setupFiles: ['./src/test-setup.ts'], css: false },
});
