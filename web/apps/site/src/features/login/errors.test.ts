import { describe, expect, it } from 'vitest';
import { loginErrorFromSearch } from './errors';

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
