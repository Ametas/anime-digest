import { describe, expect, it } from 'vitest';
import { QUERY_DEFAULTS } from './queryDefaults';

const api = (status: number, retryAfterSecs?: number) => Object.assign(new Error('api'), { status, retryAfterSecs });

describe('настройки запросов', () => {
  it('повторяет сетевой сбой, 5xx и 429, но не остальные 4xx', () => {
    expect(QUERY_DEFAULTS.retry(0, new TypeError('Failed to fetch'))).toBe(true);
    expect(QUERY_DEFAULTS.retry(0, api(503))).toBe(true);
    expect(QUERY_DEFAULTS.retry(0, api(429))).toBe(true);
    expect(QUERY_DEFAULTS.retry(0, api(404))).toBe(false);
    expect(QUERY_DEFAULTS.retry(0, api(401))).toBe(false);
  });

  it('повторяет не больше трёх раз', () => {
    expect(QUERY_DEFAULTS.retry(2, api(500))).toBe(true);
    expect(QUERY_DEFAULTS.retry(3, api(500))).toBe(false);
  });

  it('при 429 ждёт, сколько сказал сервер (не дольше десяти секунд), иначе — нарастающая пауза', () => {
    expect(QUERY_DEFAULTS.retryDelay(0, api(429, 4))).toBe(4000);
    expect(QUERY_DEFAULTS.retryDelay(0, api(429, 60))).toBe(10_000);
    expect(QUERY_DEFAULTS.retryDelay(0, api(500))).toBe(1000);
    expect(QUERY_DEFAULTS.retryDelay(1, api(500))).toBe(2000);
    expect(QUERY_DEFAULTS.retryDelay(9, api(500))).toBe(8000);
  });
});
