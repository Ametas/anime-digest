import { flushSync } from 'react-dom';
import { reducedMotion } from './useReducedMotion';

/**
 * Правка, после которой элементы переезжают на новое место, а не появляются там: браузер сравнивает снимки до и после (View Transitions).
 * Переезжают элементы со своим `view-transition-name`, остальное проявляется. Без поддержки и при «уменьшить движение» правка мгновенная.
 */
export function morph(update: () => void): void {
  if (reducedMotion() || typeof document.startViewTransition !== 'function') return update();
  document.startViewTransition(() => flushSync(update));
}
