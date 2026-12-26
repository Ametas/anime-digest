import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const read = (file: string) => readFileSync(resolve(process.cwd(), 'src/features', file), 'utf8');
/** Строка ленты — своя, плитки «Сейчас смотрю» и «Любимое» — общая `TitleTile`. */
const ROWS = [['event', 'profile/Blocks.module.css'], ['card', 'diary/cards.module.css']] as const;

/**
 * Строки профиля открываются растянутой кнопкой (`Button variant="row"`, `OverlayButton`): она занимает всю ближайшую
 * позиционированную родительскую область. Без `position: relative` у строки кнопка растягивается на всю страницу:
 * подсвечивается всё, а клик открывает последний тайтл списка.
 */
describe('строки профиля с растянутой кнопкой', () => {
  for (const [row, file] of ROWS) {
    it(`.${row} задаёт position: relative`, () => {
      const rule = new RegExp(`^\\.${row}\\s*\\{([^}]*)\\}`, 'm').exec(read(file));
      expect(rule, `правило .${row}`).not.toBeNull();
      expect(rule![1]).toMatch(/position:\s*relative/);
    });
  }
});
