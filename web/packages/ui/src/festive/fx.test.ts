import { describe, expect, it, vi } from 'vitest';
import { build, covered, draw, FXCFG, particleCount, type Season, spawn, step } from './fx';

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

  it('под блоком частица мягкая, снаружи чёткая, у края — наполовину', () => {
    const boxes = [{ left: 0, top: 0, right: 100, bottom: 100 }];
    expect(covered(boxes, 50, 50)).toBe(1);
    expect(covered(boxes, 0, 50)).toBe(0.5);
    expect(covered(boxes, 150, 50)).toBe(0);
    expect(covered([], 50, 50)).toBe(0);
  });

  it('у края рисует и чёткую фигуру, и размытый отпечаток, внутри — только отпечаток', () => {
    const ctx = { save: vi.fn(), restore: vi.fn(), translate: vi.fn(), rotate: vi.fn(), beginPath: vi.fn(), arc: vi.fn(), fill: vi.fn(), stroke: vi.fn(), drawImage: vi.fn() };
    const p = spawn('winter', false, 100, 100, true);
    const stamp = () => ({ width: 40 }) as HTMLCanvasElement;
    const count = (soft: number) => { ctx.fill.mockClear(); ctx.drawImage.mockClear(); draw(ctx as unknown as CanvasRenderingContext2D, p, 'winter', 0, false, soft, stamp, 2); return [ctx.fill.mock.calls.length, ctx.drawImage.mock.calls.length]; };
    expect(count(0)).toEqual([1, 0]);
    expect(count(0.5)).toEqual([1, 1]);
    expect(count(1)).toEqual([0, 1]);
    expect(ctx.drawImage.mock.calls[0]!.slice(1)).toEqual([-10, -10, 20, 20]);
  });
});
