import { describe, expect, it } from 'vitest';
import { type Entry, maxProgress, rowKey } from './model';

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
