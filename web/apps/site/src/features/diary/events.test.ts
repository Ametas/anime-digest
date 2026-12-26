import { describe, expect, it } from 'vitest';
import { eventLabel, whenLabel } from './events';

const base = { at: '2026-12-14T10:00:00Z', title: { id: 1, name: 'x' } } as never;

describe('eventLabel', () => {
  it('понимает поля события и не падает без них', () => {
    expect(eventLabel({ ...(base as object), kind: 'progress', data: { to: 5 } } as never)).toEqual({ key: 'profile.activity.progress', values: { count: 5 } });
    expect(eventLabel({ ...(base as object), kind: 'progress', data: null } as never).key).toBe('profile.activity.progressPlain');
    expect(eventLabel({ ...(base as object), kind: 'rating', data: { from: 7, to: 9 } } as never).values).toEqual({ rating: 9 });
    expect(eventLabel({ ...(base as object), kind: 'status', data: { status: 'completed' } } as never).values).toEqual({ status: 'completed' });
    expect(eventLabel({ ...(base as object), kind: 'weird', data: {} } as never).key).toBe('profile.activity.other');
  });
});

describe('whenLabel', () => {
  const now = new Date(2026, 11, 14, 12);
  it('сегодня, вчера и дальше короткая дата', () => {
    expect(whenLabel(new Date(2026, 11, 14, 8).toISOString(), now, 'ru')).toBe('сегодня');
    expect(whenLabel(new Date(2026, 11, 13, 23).toISOString(), now, 'ru')).toBe('вчера');
    expect(whenLabel(new Date(2026, 11, 1, 10).toISOString(), now, 'ru')).toMatch(/1\s+дек/);
  });
});
