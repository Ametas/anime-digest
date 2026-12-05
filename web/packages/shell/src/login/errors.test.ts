import { describe, expect, it } from 'vitest';
import { loginErrorFromProblem } from './errors';

describe('loginErrorFromProblem', () => {
  it('берёт причину из extra.reason, лимит — rate, остальное — internal', () => {
    expect(loginErrorFromProblem(401, { code: 'login_rejected', extra: { reason: 'replay' } })).toBe('replay');
    expect(loginErrorFromProblem(429, {})).toBe('rate');
    expect(loginErrorFromProblem(401, { extra: { reason: '<script>' } })).toBe('internal');
    expect(loginErrorFromProblem(500, null)).toBe('internal');
  });
});
