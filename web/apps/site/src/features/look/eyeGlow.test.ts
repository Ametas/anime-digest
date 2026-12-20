import { describe, expect, it } from 'vitest';
import { eyesOf, GLOW, glowGain, glowValue, parseColor } from './eyeGlow';

const v = (color: string, x = GLOW, auto = true) => glowValue(x, glowGain(parseColor(color)!, auto));

describe('свечение глаз: автокоррекция из спецификации', () => {
  it('при 28 % цвета из таблицы дают 51 %, 28 %, 28 %; без коррекции — все 28 %', () => {
    expect(['#ff386e', '#ff692d', '#ffbf36'].map((c) => Math.round(v(c) * 100))).toEqual([51, 28, 28]);
    expect(['#ff386e', '#ff692d', '#ffbf36'].map((c) => Math.round(v(c, GLOW, false) * 100))).toEqual([28, 28, 28]);
  });

  it('0 и 100 % не меняются, кривая монотонна и непрерывна в точке k, усиление не больше 2', () => {
    for (const c of ['#ff386e', '#000000', '#ffffff', '#a78bfa']) {
      const gain = glowGain(parseColor(c)!);
      expect(gain).toBeGreaterThanOrEqual(1);
      expect(gain).toBeLessThanOrEqual(2);
      expect(glowValue(0, gain)).toBe(0);
      expect(glowValue(1, gain)).toBeCloseTo(1, 10);
      const k = 0.5 / gain;
      expect(glowValue(k - 1e-9, gain)).toBeCloseTo(glowValue(k + 1e-9, gain), 6);
      let prev = -1;
      for (let x = 0; x <= 1; x += 0.01) {
        const y = glowValue(x, gain);
        expect(y).toBeGreaterThanOrEqual(prev);
        prev = y;
      }
    }
    expect(glowGain([0, 0, 0])).toBe(2);
  });

  it('цвет читается из hex и rgb, неизвестный маскот остаётся без свечения', () => {
    expect(parseColor('#fff')).toEqual([1, 1, 1]);
    expect(parseColor('rgb(255, 0, 51)')).toEqual([1, 0, 0.2]);
    expect(parseColor('oklch(0.7 0.1 300)')).toBeNull();
    expect(eyesOf('aya')?.pupil).toBe('slit');
    expect(eyesOf('rei')?.pupil).toBe('round');
    expect(eyesOf('seraph')?.eyes).toHaveLength(2);
    expect(eyesOf('unknown')).toBeNull();
  });
});
