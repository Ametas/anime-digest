import { describe, expect, it } from 'vitest';
import { loginErrorFromProblem, loginErrorFromSearch } from './errors';

describe('loginErrorFromSearch', () => {
  it('нет параметра — нет ошибки', () => {
    expect(loginErrorFromSearch('')).toBeNull();
    expect(loginErrorFromSearch('?x=1')).toBeNull();
  });
  it('известные коды проходят', () => {
    expect(loginErrorFromSearch('?error=expired')).toBe('expired');
    expect(loginErrorFromSearch('?error=replay')).toBe('replay');
  });
  it('чужое значение не попадает в интерфейс', () => {
    expect(loginErrorFromSearch('?error=<script>')).toBe('internal');
  });
});

describe('loginErrorFromProblem', () => {
  it('берёт причину из extra.reason, лимит — rate, остальное — internal', () => {
    expect(loginErrorFromProblem(401, { code: 'login_rejected', extra: { reason: 'replay' } })).toBe('replay');
    expect(loginErrorFromProblem(429, {})).toBe('rate');
    expect(loginErrorFromProblem(401, { extra: { reason: '<script>' } })).toBe('internal');
    expect(loginErrorFromProblem(500, null)).toBe('internal');
  });
});
