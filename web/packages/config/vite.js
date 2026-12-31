import { fileURLToPath } from 'node:url';

/** Подмены пакетов, общие для сайта и админки: без них зависимость вставляет стиль, который блокирует политика безопасности. */
export const alias = { 'react-style-singleton': fileURLToPath(new URL('./styleSingleton.js', import.meta.url)) };

const local = (port) => ({ target: `http://127.0.0.1:${port}`, rewrite: (path) => path.replace(/^\/api/, '') });

/** `/api` в dev, как это делает Caddy в проде: редакция и дайджест — в сервисе публикаций (8081), остальное — в api (8080). */
export const devProxy = { '^/api/v1/admin/(editorial|channel)([/?]|$)': local(8081), '/api': local(8080) };
