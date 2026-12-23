import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

afterEach(cleanup);

// jsdom не знает ResizeObserver и pointer capture: они нужны примитивам Radix.
class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}
globalThis.ResizeObserver ??= ResizeObserverStub;
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.scrollIntoView ??= () => {};
// jsdom не умеет прокручивать окно: вызовы просто молчат (иначе он пишет «not implemented» в консоль)
window.scrollTo = () => {};
window.scrollBy = () => {};
// захват указателя нужен свайпу уведомлений (sonner)
Element.prototype.setPointerCapture ??= () => {};

// jsdom не реализует matchMedia (его читает sonner).
// В тестах система «просит уменьшить движение»: счёт чисел, рост полос и наклон обложек выключены, итог виден сразу (детерминированно).
window.matchMedia ??= ((query: string) => ({
  matches: query.includes('prefers-reduced-motion'), media: query, onchange: null,
  addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false,
})) as typeof window.matchMedia;

// jsdom не рисует на canvas: getContext возвращает null без шума в консоли, компоненты с холстом (сезонные эффекты, мишура) просто ничего не рисуют.
HTMLCanvasElement.prototype.getContext = (() => null) as typeof HTMLCanvasElement.prototype.getContext;
