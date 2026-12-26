import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = readFileSync(resolve(process.cwd(), 'src/base.css'), 'utf8');

describe('наведение на строку списка (base.css)', () => {
  it('последняя колонка с растяжкой не сдвигается: transform на предке сжимает кликабельную область до колонки', () => {
    const rule = css.split('\n').find((l) => l.includes('[data-row]:hover > :last-child'));
    expect(rule, 'правило сдвига последней колонки').toBeDefined();
    // без исключения карточка, где колонка с кнопкой идёт последней, открывается только по тексту (обложка и номер мертвы)
    expect(rule).toContain(':not(:has([data-row-link]))');
  });

  it('сдвигаемые по наведению блоки пропускают клик к растяжке, а кнопки внутри остаются кликабельными', () => {
    // transform ставит блок над растяжкой: без этого клик по тексту, тегам и пустым местам карточки пропадает
    expect(css).toMatch(/\[data-row\]:hover > :has\(\[data-row-link\]\) > :not\(\[data-row-link\]\) \{ pointer-events: none; \}/);
    expect(css).toMatch(/\[data-row\]:hover :is\(a, button[^)]*\) \{ pointer-events: auto; \}/);
  });

  it('полосы прокрутки везде тонкие и цвета рамки, без дорожки', () => {
    expect(css).toMatch(/^\* \{ scrollbar-width: thin; scrollbar-color: var\(--bd3\) transparent; \}$/m);
  });
});

describe('общие приёмы блоков и карточек (base.css)', () => {
  it('стекло становится сплошным, если просят меньше прозрачности, и нигде не размывает фон вживую', () => {
    expect(css).toMatch(/@media \(prefers-reduced-transparency: reduce\) \{\s*\[data-glass\] \{ background: var\(--s1\); \}/);
    // живое размытие под блоками — 90 % работы видеокарты: каждый кадр декора пересчитывал бы его заново
    expect(css.replace(/\/\*[\s\S]*?\*\//g, '')).not.toContain('backdrop-filter');
  });

  it('бесконечный декор сам не идёт: его двигает общий счётчик кадров', () => {
    expect(css).toContain('[data-ambient] { animation-play-state: paused !important; }');
  });

  it('обложка увеличивается от наведения и от фокуса на всю карточку', () => {
    expect(css).toMatch(/:hover > \[data-zoom\], :focus-within > \[data-zoom\] \{ transform: scale\(/);
  });
});
