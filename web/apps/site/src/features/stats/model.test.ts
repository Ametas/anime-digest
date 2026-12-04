import { describe, expect, it } from 'vitest';
import { monthDate, splitMinutes } from './model';

describe('model статистики', () => {
  it('минуты раскладываются на сутки, часы и минуты', () => {
    expect(splitMinutes(0)).toEqual({ days: 0, hours: 0, minutes: 0 });
    expect(splitMinutes(59)).toEqual({ days: 0, hours: 0, minutes: 59 });
    expect(splitMinutes(1440 + 125)).toEqual({ days: 1, hours: 2, minutes: 5 });
    expect(splitMinutes(-5)).toEqual({ days: 0, hours: 0, minutes: 0 });
  });

  it('месяц читается как первое число в UTC независимо от часового пояса', () => {
    expect(monthDate('2026-03').toISOString()).toBe('2026-03-01T00:00:00.000Z');
    expect(monthDate('2026-12-01').toISOString()).toBe('2026-12-01T00:00:00.000Z');
  });
});
