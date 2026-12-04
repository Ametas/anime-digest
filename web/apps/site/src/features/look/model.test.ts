import { describe, expect, it } from 'vitest';
import { DEFAULT_PREFS, festOn, fxOn, holidayNow, holidayOn, seasonNow, seasonOf, untilNewYear } from './model';

const at = (y: number, m: number, d: number, h = 12) => new Date(y, m - 1, d, h);

describe('сезон и праздник по дате', () => {
  it('сезон по месяцу: декабрь — зима, март — весна, июнь — лето, сентябрь — осень', () => {
    expect([at(2026, 12, 1), at(2026, 2, 28), at(2026, 3, 1), at(2026, 6, 1), at(2026, 9, 1)].map(seasonOf)).toEqual(['winter', 'winter', 'spring', 'summer', 'autumn']);
  });

  it('Новый год идёт с 1 декабря по 14 января и переходит через конец года', () => {
    expect(holidayOn(at(2026, 12, 1))?.key).toBe('newyear');
    expect(holidayOn(at(2027, 1, 14))?.key).toBe('newyear');
    expect(holidayOn(at(2027, 1, 15))).toBeNull();
    expect(holidayOn(at(2026, 11, 30))).toBeNull();
  });

  it('остальные праздники по своим окнам', () => {
    expect(holidayOn(at(2026, 2, 22))?.key).toBe('defender');
    expect(holidayOn(at(2026, 3, 8))?.key).toBe('women');
    expect(holidayOn(at(2026, 5, 9))?.key).toBe('victory');
    expect(holidayOn(at(2026, 10, 31))?.key).toBe('halloween');
    expect(holidayOn(at(2026, 7, 4))).toBeNull();
  });
});

describe('выбор администратора и личный выбор', () => {
  const now = at(2026, 12, 4);

  it('праздник: off выключает, конкретный сильнее календаря, auto — по календарю', () => {
    expect(holidayNow({ holiday: 'off' }, now)).toBeNull();
    expect(holidayNow({ holiday: 'halloween' }, now)?.key).toBe('halloween');
    expect(holidayNow({ holiday: 'auto' }, now)?.key).toBe('newyear');
    expect(holidayNow(undefined, now)?.key).toBe('newyear');
    expect(holidayNow({ holiday: 'unknown' }, now)).toBeNull();
  });

  it('сезон: личный выбор сильнее администратора, администратор сильнее даты', () => {
    expect(seasonNow({ season: 'summer' }, { season: 'autumn' }, now)).toBe('summer');
    expect(seasonNow({ season: 'auto' }, { season: 'autumn' }, now)).toBe('autumn');
    expect(seasonNow({ season: 'auto' }, { season: 'auto' }, now)).toBe('winter');
    expect(seasonNow({ season: 'auto' }, undefined, now)).toBe('winter');
  });

  it('эффекты: запрет администратора и «уменьшить движение» сильнее личного включения', () => {
    expect(fxOn({ fx: true }, { fx: true }, false)).toBe(true);
    expect(fxOn({ fx: true }, { fx: false }, false)).toBe(false);
    expect(fxOn({ fx: true }, { fx: true }, true)).toBe(false);
    expect(fxOn({ fx: false }, { fx: true }, false)).toBe(false);
    expect(fxOn({ fx: true }, undefined, false)).toBe(true);
  });

  it('праздничное оформление нужно готовому празднику и согласию пользователя', () => {
    expect(festOn(DEFAULT_PREFS, { holiday: 'auto' }, now)).toBe(true);
    expect(festOn({ fest: false }, { holiday: 'auto' }, now)).toBe(false);
    expect(festOn(DEFAULT_PREFS, { holiday: 'off' }, now)).toBe(false);
    expect(festOn(DEFAULT_PREFS, { holiday: 'halloween' }, now)).toBe(false);
  });
});

describe('отсчёт до Нового года', () => {
  it('раскладывает остаток на дни, часы, минуты и секунды', () => {
    const left = untilNewYear(new Date(2026, 11, 31, 22, 58, 30));
    expect(left).toEqual({ year: 2027, days: 0, hours: 1, minutes: 1, seconds: 30 });
  });

  it('после полуночи 1 января отсчёт идёт до следующего года', () => {
    expect(untilNewYear(new Date(2027, 0, 1, 0, 0, 1)).year).toBe(2028);
  });
});
