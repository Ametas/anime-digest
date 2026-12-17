import { describe, expect, it } from 'vitest';
import { addDays, canMark, isOut, type ScheduleItem, todayIn, weekDays, weekStart } from './model';

const item = (extra: Partial<ScheduleItem> = {}): ScheduleItem => ({
  title: { id: 1, name: 'T', slug: '', name_orig: 'T', release_status: 'ongoing', episodes_aired: 3, sources: [] },
  kind: 'air_jp', episode: 4, at: '2026-12-04T10:00:00Z', precision: 'exact', status: 'watching', progress: 3, ...extra,
});

describe('model расписания', () => {
  it('неделя начинается с понедельника, в том числе от воскресенья и через границу месяца', () => {
    expect(weekStart('2026-12-04')).toBe('2026-11-30'); // пятница → понедельник 30 ноября
    expect(weekStart('2026-11-30')).toBe('2026-11-30');
    expect(weekStart('2026-12-06')).toBe('2026-11-30'); // воскресенье
    expect(weekDays('2026-11-30')).toEqual(['2026-11-30', '2026-12-01', '2026-12-02', '2026-12-03', '2026-12-04', '2026-12-05', '2026-12-06']);
    expect(addDays('2026-12-31', 1)).toBe('2027-01-01');
  });

  it('«сегодня» считается в поясе пользователя', () => {
    const now = new Date('2026-12-04T22:30:00Z');
    expect(todayIn('UTC', now)).toBe('2026-12-04');
    expect(todayIn('Asia/Tokyo', now)).toBe('2026-12-05');
    expect(todayIn('America/Los_Angeles', now)).toBe('2026-12-04');
  });

  it('серию можно отметить только у «Смотрю» и только если она ещё не отмечена', () => {
    expect(canMark(item())).toBe(true);
    expect(canMark(item({ progress: 4 }))).toBe(false);
    expect(canMark(item({ status: 'planned' }))).toBe(false);
    expect(canMark(item({ status: null, progress: null }))).toBe(false);
    expect(canMark(item({ episode: 12.5, progress: 11 }))).toBe(true);
  });

  it('точное время сравнивается с «сейчас», «только день» — с концом дня', () => {
    const now = new Date('2026-12-04T12:00:00Z');
    expect(isOut(item(), '2026-12-04', '2026-12-04', now)).toBe(true);
    expect(isOut(item({ at: '2026-12-04T13:00:00Z' }), '2026-12-04', '2026-12-04', now)).toBe(false);
    expect(isOut(item({ precision: 'day' }), '2026-12-04', '2026-12-04', now)).toBe(false);
    expect(isOut(item({ precision: 'day' }), '2026-12-03', '2026-12-04', now)).toBe(true);
  });
});
