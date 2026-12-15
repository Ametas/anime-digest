import { describe, expect, it } from 'vitest';
import { centered, clamp, drag, OUT, rect } from './iconMath';

describe('положение иконки', () => {
  it('по умолчанию вписана с запасом по центру', () => {
    expect(rect(2000, 1000, centered)).toEqual({ x: -512, y: 0, width: 2048, height: OUT });
    expect(rect(1000, 1000, centered)).toEqual({ x: 0, y: 0, width: OUT, height: OUT });
  });

  it('масштаб растёт от центра, сдвиг двигает картинку', () => {
    const r = rect(1000, 1000, { zoom: 2, dx: 100, dy: -50 });
    expect(r).toEqual({ x: -512 + 100, y: -512 - 50, width: 2048, height: 2048 });
  });

  it('границы: масштаб 0,5…4, центр не дальше края квадрата', () => {
    expect(clamp({ zoom: 9, dx: 9999, dy: -9999 })).toEqual({ zoom: 4, dx: 512, dy: -512 });
    expect(clamp({ zoom: 0.1, dx: 0, dy: 0 }).zoom).toBe(0.5);
  });

  it('перетаскивание в пикселях экрана пересчитывается в итоговый квадрат', () => {
    expect(drag(centered, 10, -5, 512)).toEqual({ zoom: 1, dx: 20, dy: -10 });
  });
});
