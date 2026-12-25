import { fileURLToPath } from 'node:url';

/** Подмены пакетов, общие для сайта и админки: без них зависимость вставляет стиль, который блокирует политика безопасности. */
export const alias = { 'react-style-singleton': fileURLToPath(new URL('./styleSingleton.js', import.meta.url)) };
