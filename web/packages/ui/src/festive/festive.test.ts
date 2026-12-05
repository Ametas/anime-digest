import { describe, expect, it } from 'vitest';
import { BULB_COLORS, confettiPieces, garlandShape } from './festive';

describe('гирлянда', () => {
  it('на широком экране дуги по 150 с тремя лампочками, на узком — по 110 с двумя', () => {
    const wide = garlandShape(1440);
    expect(wide.bulbs).toHaveLength((Math.ceil(1440 / 150) + 1) * 3);
    const narrow = garlandShape(390);
    expect(narrow.bulbs).toHaveLength((Math.ceil(390 / 110) + 1) * 2);
  });

  it('провод — набор дуг от верхнего края, лампочки пронумерованы подряд', () => {
    const g = garlandShape(1000);
    expect(g.wire.startsWith('M')).toBe(true);
    expect((g.wire.match(/Q/g) ?? []).length).toBe(Math.ceil(1000 / 150) + 1);
    expect(g.bulbs.map((b) => b.k)).toEqual(g.bulbs.map((_, i) => i));
  });

  it('лампочки провисают ниже точек подвеса, но не глубже провиса', () => {
    for (const b of garlandShape(1280).bulbs) {
      expect(b.y).toBeGreaterThan(-4);
      expect(b.y).toBeLessThanOrEqual(24);
    }
  });
});

describe('конфетти', () => {
  it('110 кусочков над экраном цветов лампочек', () => {
    const ps = confettiPieces(1000, 800);
    expect(ps).toHaveLength(110);
    expect(ps.every((p) => p.y < 0 && BULB_COLORS.includes(p.c as (typeof BULB_COLORS)[number]))).toBe(true);
  });
});
