import { describe, expect, it } from 'vitest';
import { buildParams, emptyParams, readParams } from './params';

describe('параметры правил', () => {
  it('собирает параметры по виду и не пропускает недозаполненную форму', () => {
    expect(buildParams('titles', emptyParams)).toBeNull();
    expect(buildParams('titles', { ...emptyParams, titles: [{ id: '50392', name: 'Раб' }] })).toEqual({ ids: ['50392'] });
    expect(buildParams('franchise_complete', emptyParams)).toBeNull();
    expect(buildParams('franchise_complete', { ...emptyParams, franchise: { id: 7, name: 'Сага' }, all: true })).toEqual({ franchise_id: 7, all: true });
    expect(buildParams('genre_completed', { ...emptyParams, genreId: '9', genreNames: 'ecchi, этти' })).toEqual({ shikimori_id: 9, names: ['ecchi', 'этти'] });
    expect(buildParams('genre_completed', { ...emptyParams, genreId: 'x' })).toBeNull();
    expect(buildParams('dropped_early', { ...emptyParams, maxProgress: '3' })).toEqual({ max_progress: 3 });
    expect(buildParams('dropped_early', { ...emptyParams, maxProgress: '' })).toBeNull();
    expect(buildParams('returned', emptyParams)).toEqual({});
    expect(buildParams('nope', emptyParams)).toBeNull();
  });

  it('читает сохранённое правило обратно в форму', () => {
    expect(readParams({ kind: 'titles', params: { ids: ['1', '2'] } as never }).titles.map((t) => t.id)).toEqual(['1', '2']);
    expect(readParams({ kind: 'titles', params: { ids: ['1', '2'] } as never, titles: [{ id: '2', name: 'Раб спецотряда' }] }).titles).toEqual([
      { id: '1', name: null },
      { id: '2', name: 'Раб спецотряда' },
    ]);
    expect(readParams({ kind: 'franchise_complete', params: { franchise_id: 5, all: true } as never, franchise: { id: 5, name: 'Сага' } }).franchise).toEqual({ id: 5, name: 'Сага' });
    expect(readParams({ kind: 'franchise_complete', params: { franchise_id: 5, all: false } as never })).toMatchObject({ franchise: { id: 5 }, all: false });
    expect(readParams({ kind: 'genre_completed', params: { shikimori_id: 9, names: ['ecchi'] } as never })).toMatchObject({ genreId: '9', genreNames: 'ecchi' });
    expect(readParams({ kind: 'dropped_early', params: { max_progress: 4 } as never }).maxProgress).toBe('4');
  });
});
