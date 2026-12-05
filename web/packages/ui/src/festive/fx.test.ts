import { describe, expect, it } from 'vitest';
import { build, FXCFG, particleCount, type Season, spawn, step } from './fx';

const SEASONS = Object.keys(FXCFG) as Season[];

const seq = (values: number[]) => { let i = 0; return () => values[i++ % values.length]!; };

describe('сезонные частицы', () => {
  it('число частиц растёт с площадью экрана, но не меньше 24 и не больше 1.4 от базового', () => {
    expect(particleCount('winter', 320, 480)).toBe(24);
    expect(particleCount('winter', 1024, 1000)).toBe(70);
    expect(particleCount('winter', 4000, 3000)).toBe(98);
  });

  it('частицы укладываются в диапазоны сезона', () => {
    for (const season of SEASONS) {
      const c = FXCFG[season];
      for (const p of build(season, false, 1280, 800)) {
        expect(p.r).toBeGreaterThanOrEqual(c.r[0]);
        expect(p.r).toBeLessThanOrEqual(c.r[1]);
        expect(p.vy).toBeGreaterThanOrEqual(c.vy[0]);
        expect(p.vy).toBeLessThanOrEqual(c.vy[1]);
        expect(c.col.d).toContain(p.c);
      }
    }
  });

  it('светлая тема берёт светлые цвета палитры', () => {
    expect(FXCFG.winter.col.l).toContain(spawn('winter', true, 100, 100, true).c);
  });

  it('новая частица появляется за верхним краем, светлячок — за нижним, первая — где угодно', () => {
    expect(spawn('winter', false, 100, 100, false).y).toBe(-20);
    expect(spawn('summer', false, 100, 100, false).y).toBe(120);
    expect(spawn('autumn', false, 100, 100, true, seq([0.5])).y).toBe(50);
  });

  it('шаг двигает частицу, замыкает боковые края и заменяет ушедшую вниз', () => {
    const [p] = build('winter', false, 100, 100);
    const wrapped = { ...p!, x: 141, vx: 0, vy: 0 };
    const gone = { ...p!, y: 131, vx: 0, vy: 0 };
    const ps = [wrapped, gone];
    step(ps, 0.016, 'winter', false, 100, 100);
    expect(ps[0]!.x).toBe(-40);
    expect(ps[1]!.y).toBe(-20);
  });
});
