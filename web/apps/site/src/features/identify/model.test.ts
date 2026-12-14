import { describe, expect, it } from 'vitest';
import { cropRect, formatAt } from './model';

describe('кадр и время сцены', () => {
  it('обрезка убирает полосы сверху и снизу и не выходит за кадр', () => {
    expect(cropRect(2000, 1000)).toEqual([0, 30, 2000, 910]);
    const [, y, , h] = cropRect(100, 10);
    expect(y + h).toBeLessThanOrEqual(10);
    expect(cropRect(1, 1)[3]).toBeGreaterThanOrEqual(1);
  });

  it('время сцены: минуты и секунды, у длинных серий часы', () => {
    expect(formatAt(514.4)).toBe('8:34');
    expect(formatAt(5)).toBe('0:05');
    expect(formatAt(3725)).toBe('1:02:05');
    expect(formatAt(-3)).toBe('0:00');
  });
});
