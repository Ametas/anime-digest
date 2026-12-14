import { describe, expect, it } from 'vitest';
import { eventLabel, initialOf } from './model';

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

describe('initialOf', () => {
  it('берёт первую букву имени, в том числе из эмодзи-пар', () => {
    expect(initialOf('  аня')).toBe('А');
    expect(initialOf('')).toBe('?');
  });
});
