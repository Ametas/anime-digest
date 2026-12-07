/**
 * Админка может работать как отдельная страница (`/admin/`) и встроенной в оболочку сайта (`mountAdmin`, см. `embed.tsx`). Во встроенном виде
 * навигацию и «На сайт» даёт боковая панель сайта, а отступы страницы — сама оболочка.
 */
let embedded = false;

export const isEmbedded = () => embedded;
export const setEmbedded = (value: boolean) => { embedded = value; };
