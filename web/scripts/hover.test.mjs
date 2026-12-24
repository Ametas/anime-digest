// Эффекты наведения живут только внутри `@media (hover: hover)`: на сенсорном экране `:hover` остаётся после нажатия, и кнопка «залипает» закрашенной.
import assert from 'node:assert/strict';
import { globSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('..', import.meta.url));
/** Вложенное правило с просмотром анимации награды: после касания она просто доигрывает. */
const ALLOWED = ['packages/ui/src/primitives/Medallion/Medallion.module.css'];

/** Селекторы с `:hover`, у которых ни один внешний блок не проверяет, что есть мышь. */
export function loose(css) {
  const stack = [];
  const found = [];
  for (const [, head, mark] of css.replace(/\/\*[\s\S]*?\*\//g, '').matchAll(/([^{};]*)([{};])/g)) {
    if (mark === '}') stack.pop();
    if (mark !== '{') continue;
    const selector = head.trim();
    if (selector.includes(':hover') && !stack.some((s) => s.includes('hover: hover'))) found.push(selector);
    stack.push(selector);
  }
  return found;
}

test('сторож видит наведение вне проверки и не ругается на остальное', () => {
  assert.deepEqual(loose('.a:hover { color: red; } @media (hover: hover) { .b:hover { color: red; } } .c { color: red; }'), ['.a:hover']);
});

test('эффекты наведения включаются только там, где есть мышь', () => {
  const files = globSync('{packages,apps}/*/src/**/*.css', { cwd: root }).filter((f) => !ALLOWED.includes(f));
  assert.ok(files.length > 50, 'стили не нашлись');
  const wrong = files.flatMap((f) => loose(readFileSync(`${root}/${f}`, 'utf8')).map((s) => `${f}: ${s}`));
  assert.deepEqual(wrong, []);
});
