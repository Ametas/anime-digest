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
    expect(inviteLink({ bot: 'https://t.me/hub_bot' }, 'abc')).toBe('https://t.me/hub_bot?start=inv_abc');
    expect(inviteLink({}, 'abc')).toBe('/start inv_abc');
    // миниапп включён: ссылка ведёт в него, и вставленная вручную она тоже понятна
    const link = inviteLink({ app: 'https://t.me/hub_bot?startapp', bot: 'https://t.me/diary_bot' }, 'abcdefgh234567ab');
    expect(link).toBe('https://t.me/hub_bot?startapp=friends_invite_inv-abcdefgh234567ab');
    expect(inviteCode(link)).toBe('abcdefgh234567ab');
  });
});
