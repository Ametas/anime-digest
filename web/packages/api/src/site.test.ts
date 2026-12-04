import { describe, expect, it } from 'vitest';
import { telegramCallbackPath } from './site';

describe('telegramCallbackPath', () => {
  it('относительный путь без домена, метка экранируется', () => {
    expect(telegramCallbackPath('abc-_')).toBe('/api/v1/auth/telegram/callback?state=abc-_');
    expect(telegramCallbackPath('a&b=c')).toBe('/api/v1/auth/telegram/callback?state=a%26b%3Dc');
  });
});
