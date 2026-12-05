import { afterEach, describe, expect, it } from 'vitest';
import { clearHash, readTelegramResult, rememberLoginState, takeLoginState, telegramAuthUrl } from './telegramLogin';

const encode = (value: unknown, urlSafe = false) => {
  const bytes = new TextEncoder().encode(JSON.stringify(value));
  const b64 = btoa(String.fromCharCode(...bytes));
  return urlSafe ? b64.replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '') : b64;
};

afterEach(() => window.sessionStorage.clear());

describe('telegramAuthUrl', () => {
  it('ведёт на oauth.telegram.org с ботом, источником и возвратом на нашу страницу', () => {
    const url = new URL(telegramAuthUrl('777', 'https://site.example', '/login.html'));
    expect(url.origin + url.pathname).toBe('https://oauth.telegram.org/auth');
    expect(url.searchParams.get('bot_id')).toBe('777');
    expect(url.searchParams.get('origin')).toBe('https://site.example');
    expect(url.searchParams.get('return_to')).toBe('https://site.example/login.html');
  });
});

describe('readTelegramResult', () => {
  const fields = { id: 42, first_name: 'Аня', username: 'anya', auth_date: 1_780_000_000, hash: 'ab'.repeat(32) };

  it('читает поля: числа остаются числами, имена в UTF-8', () => {
    expect(readTelegramResult(`#tgAuthResult=${encode(fields)}`)).toEqual(fields);
  });
  it('понимает url-safe base64 без выравнивания и процентное кодирование', () => {
    expect(readTelegramResult(`#tgAuthResult=${encode(fields, true)}`)).toEqual(fields);
    expect(readTelegramResult(`#tgAuthResult=${encodeURIComponent(encode(fields))}`)).toEqual(fields);
  });
  it('чужой фрагмент, мусор и набор без hash — не ответ Telegram', () => {
    expect(readTelegramResult('')).toBeNull();
    expect(readTelegramResult('#something')).toBeNull();
    expect(readTelegramResult('#tgAuthResult=%%%')).toBeNull();
    expect(readTelegramResult(`#tgAuthResult=${encode([1, 2])}`)).toBeNull();
    expect(readTelegramResult(`#tgAuthResult=${encode({ id: 1 })}`)).toBeNull();
    expect(readTelegramResult(`#tgAuthResult=${encode({ id: { a: 1 }, hash: 'x' })}`)).toBeNull();
  });
});

describe('метка входа и адрес', () => {
  it('метка забирается один раз', () => {
    rememberLoginState('abc');
    expect(takeLoginState()).toBe('abc');
    expect(takeLoginState()).toBe('');
  });
  it('clearHash убирает фрагмент, но оставляет путь и запрос', () => {
    window.history.replaceState(null, '', '/login.html?x=1#tgAuthResult=zzz');
    clearHash();
    expect(window.location.pathname + window.location.search + window.location.hash).toBe('/login.html?x=1');
  });
});
