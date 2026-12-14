import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = readFileSync(resolve(process.cwd(), 'src/features/profile/Blocks.module.css'), 'utf8');

/**
 * Строки профиля открываются растянутой кнопкой (`Button variant="row"`, `OverlayButton`): она занимает всю ближайшую
 * позиционированную родительскую область. Без `position: relative` у строки кнопка растягивается на всю страницу:
 * подсвечивается всё, а клик открывает последний тайтл списка.
 */
describe('строки профиля с растянутой кнопкой', () => {
  for (const row of ['card', 'rank', 'event']) {
    it(`.${row} задаёт position: relative`, () => {
      const rule = new RegExp(`^\\.${row}\\s*\\{([^}]*)\\}`, 'm').exec(css);
      expect(rule, `правило .${row}`).not.toBeNull();
      expect(rule![1]).toMatch(/position:\s*relative/);
    });
  }
});
