import { describe, expect, it } from 'vitest';
import { type Entry, glyphOf, maxProgress, percent, rowKey } from './model';

const entry = (progress: number, aired: number, total: number | null): Entry => ({
  status: 'watching', progress, updated_at: '2026-01-01T00:00:00Z', completed_now: false,
  title: { id: 7, name: 'a', name_orig: 'a', release_status: 'ongoing', episodes_aired: aired, episodes_total: total, sources: [] },
});

describe('maxProgress', () => {
  it('идущий сериал: вышедшие серии', () => expect(maxProgress(entry(3, 5, null))).toBe(5));
  it('известно общее число: оно предел', () => expect(maxProgress(entry(3, 5, 12))).toBe(12));
  it('прогресс не уменьшается, даже если данные источника отстали', () => expect(maxProgress(entry(9, 5, null))).toBe(9));
});

describe('rowKey', () => {
  it('запись и франшиза с одинаковым id не сталкиваются', () => {
    expect(rowKey({ entry: entry(1, 1, 1) })).toBe('e7');
    expect(rowKey({ franchise: { id: 7, name: 'f', entries_count: 2, completed_count: 0, updated_at: '2026-01-01T00:00:00Z' } })).toBe('f7');
  });
});

describe('percent', () => {
  it('идёт: доля от общего числа серий', () => expect(percent(entry(3, 5, 12))).toBe(25));
  it('число серий неизвестно — 0', () => expect(percent(entry(3, 5, null))).toBe(0));
  it('завершённая — 100', () => expect(percent({ ...entry(0, 5, 12), status: 'completed' })).toBe(100));
  it('не больше 100', () => expect(percent(entry(30, 5, 12))).toBe(100));
});

describe('glyphOf', () => {
  it('первая буква, в том числе иероглиф', () => {
    expect(glyphOf('  фрирен')).toBe('Ф');
    expect(glyphOf('呪術廻戦')).toBe('呪');
    expect(glyphOf('')).toBe('·');
  });
});
