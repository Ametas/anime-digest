import { describe, expect, it } from 'vitest';
import { inviteCode, inviteLink } from './model';

describe('inviteCode', () => {
  it.each([
    ['abc123', 'abc123'],
    ['  abc123  ', 'abc123'],
    ['/start inv_abc123', 'abc123'],
    ['https://t.me/hub_bot?start=inv_abc123', 'abc123'],
    ['https://t.me/hub_bot?start=inv_abc123&x=1', 'abc123'],
    ['', ''],
  ])('%s → %s', (raw, code) => expect(inviteCode(raw)).toBe(code));
});

describe('inviteLink', () => {
  it('со ссылкой бота — deep-link, без неё — команда', () => {
    expect(inviteLink('https://t.me/hub_bot', 'abc')).toBe('https://t.me/hub_bot?start=inv_abc');
    expect(inviteLink(null, 'abc')).toBe('/start inv_abc');
  });
});
