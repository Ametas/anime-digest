import { act, render, screen } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createI18n } from '@anime-hub/i18n';
import { I18nextProvider } from 'react-i18next';
import site from '../../../locales/ru/site.json';
import { haptic } from './haptic';
import { inTelegram, launches, pendingInvite, resetTelegram, showInTelegram, startInTelegram } from './launch';
import { ShortcutPanel } from './ShortcutPanel';
import { parseStart } from './start';
import { useBackButton } from './useBackButton';

const LAUNCH = `/anime/5?tab=1#tgWebAppData=${encodeURIComponent('user=1&hash=ab')}&tgWebAppVersion=9.1`;

/** Приложение Telegram вокруг страницы: складывает события и умеет слать свои. */
function telegram() {
  const events: { type: string; data: unknown }[] = [];
  vi.stubGlobal('TelegramWebviewProxy', { postEvent: (type: string, data: string) => events.push({ type, data: JSON.parse(data) }) });
  const emit = (type: string, data?: unknown) => (window as unknown as { TelegramGameProxy: { receiveEvent: (t: string, d: unknown) => void } }).TelegramGameProxy.receiveEvent(type, data);
  return { events, emit, last: (type: string) => events.filter((e) => e.type === type).at(-1)?.data };
}

function api(status = 204) {
  const bodies: unknown[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    bodies.push(await (input as Request).json());
    return new Response(status === 204 ? null : '{"code":"login_rejected"}', { status, headers: status === 204 ? {} : { 'content-type': 'application/problem+json' } });
  });
  return bodies;
}

beforeEach(() => { sessionStorage.clear(); localStorage.clear(); resetTelegram(); window.history.replaceState(null, '', '/'); });
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); document.documentElement.removeAttribute('style'); });

describe('запуск миниаппа', () => {
  it('входит по данным запуска и сразу убирает их из адреса', async () => {
    const app = telegram();
    const bodies = api();
    window.history.replaceState(null, '', LAUNCH);
    expect(await startInTelegram()).toBe('miniapp');
    expect(bodies).toEqual([{ init_data: 'user=1&hash=ab' }]);
    expect(window.location.href).toMatch(/\/anime\/5\?tab=1$/);
    expect(inTelegram()).toBe(true);
    expect(app.last('web_app_setup_swipe_behavior')).toEqual({ allow_vertical_swipe: false });
    showInTelegram();
    expect(app.events.at(-1)?.type).toBe('web_app_ready');
  });

  it('ссылка из поста канала открывает тайтл и сообщает, откуда пришли', async () => {
    telegram();
    api();
    window.history.replaceState(null, '', `/?tgWebAppStartParam=x#tgWebAppData=${encodeURIComponent('start_param=anime-5_channel-news&hash=ab')}`);
    expect(await startInTelegram()).toBe('channel-news');
    expect(window.location.href).toMatch(/\/anime\/5$/);
  });

  it.each([
    ['anime-5_bot-diary', { path: '/anime/5', tag: 'bot-diary' }],
    ['manga-7_channel-manga-chapters', { path: '/manga/7', tag: 'channel-manga-chapters' }],
    ['diary', { path: '/diary' }],
    ['anime-5_bot-diary_d17', { path: '/anime/5', tag: 'bot-diary', delivery: 17 }],
    ['friends_invite_inv-abcdefgh234567ab', { path: '/friends', tag: 'invite', invite: 'abcdefgh234567ab' }],
    ['friends_invite_inv-<b>', { path: '/friends', tag: 'invite' }],
    ['admin_<b>', {}],
    ['anime-5x', {}],
    ['constructor', {}],
    ['//evil.example', {}],
    [null, {}],
  ])('параметр запуска %s', (param, expected) => {
    expect(parseStart(param)).toEqual(expected);
  });

  it('из уведомления: открывает тайтл и отмечает, что на уведомление откликнулись; приглашение ждёт экрана друзей', async () => {
    telegram();
    const calls: string[] = [];
    vi.stubGlobal('fetch', async (input: RequestInfo | URL) => { calls.push(new URL((input as Request).url).pathname); return new Response(null, { status: 204 }); });
    const open = (param: string) => window.history.replaceState(null, '', `/#tgWebAppData=${encodeURIComponent(`start_param=${param}&hash=ab`)}`);
    open('anime-5_bot-diary_d17');
    await startInTelegram();
    expect(calls).toEqual(['/api/v1/auth/telegram/miniapp', '/api/v1/me/notify/deliveries/17/ack']);
    expect(pendingInvite()).toBeNull();
    open('friends_invite_inv-abcdefgh234567ab');
    await startInTelegram();
    expect(window.location.pathname + window.location.search).toBe('/friends');
    expect(pendingInvite()).toBe('abcdefgh234567ab');
    expect(launches()).toBe(2);
  });

  it('отклик телефона есть только в миниаппе', async () => {
    const app = telegram();
    haptic('tap');
    expect(app.events).toEqual([]);
    api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    haptic('done');
    expect(app.last('web_app_trigger_haptic_feedback')).toEqual({ type: 'notification', notification_type: 'success' });
  });

  it('ярлык предлагается, только если Telegram его умеет, и пропадает после добавления', async () => {
    const app = telegram();
    api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    const i18n = await createI18n({ ru: { site } });
    render(<I18nextProvider i18n={i18n}><ShortcutPanel /></I18nextProvider>);
    act(() => app.emit('home_screen_checked', { status: 'unsupported' }));
    expect(screen.queryByRole('button')).toBeNull();
    act(() => app.emit('home_screen_checked', { status: 'missed' }));
    screen.getByRole('button', { name: 'Добавить' }).click();
    expect(app.events.at(-1)?.type).toBe('web_app_add_to_home_screen');
    act(() => app.emit('home_screen_added'));
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('в обычном браузере чужие данные из ссылки не принимаются, но из адреса убираются', async () => {
    const bodies = api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    expect(bodies).toEqual([]);
    expect(inTelegram()).toBe(false);
    expect(window.location.hash).toBe('');
  });

  it('обновление страницы внутри Telegram: всё ещё миниапп, повторного входа нет', async () => {
    telegram();
    const bodies = api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    resetTelegram();
    await startInTelegram();
    expect(inTelegram()).toBe(true);
    expect(bodies).toHaveLength(1);
  });

  it('обычная страница, открытая браузером Telegram, миниаппом не считается', async () => {
    telegram();
    const bodies = api();
    await startInTelegram();
    expect(inTelegram()).toBe(false);
    expect(bodies).toEqual([]);
  });

  it('отказ сервера не мешает сайту открыться', async () => {
    telegram();
    api(401);
    const warn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    window.history.replaceState(null, '', LAUNCH);
    await expect(startInTelegram()).resolves.toBe('miniapp');
    expect(warn).toHaveBeenCalled();
  });

  it('отступы приходят от Telegram, ссылки наружу открывает он же', async () => {
    const app = telegram();
    api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    app.emit('safe_area_changed', { top: 59, bottom: 34, left: 0, right: 0 });
    expect(document.documentElement.style.getPropertyValue('--tg-bottom')).toBe('34px');
    const link = Object.assign(document.createElement('a'), { href: 'https://t.me/channel/5?single', target: '_blank' });
    document.body.append(link);
    link.click();
    expect(app.last('web_app_open_tg_link')).toEqual({ path_full: '/channel/5?single' });
    link.href = 'https://example.org/a';
    link.click();
    expect(app.last('web_app_open_link')).toEqual({ url: 'https://example.org/a' });
  });
});

describe('кнопка «Назад»', () => {
  function Screen() {
    useBackButton();
    return null;
  }

  it('без истории видна только при открытой шторке и закрывает её', async () => {
    const app = telegram();
    api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    const router = createMemoryRouter([{ path: '*', Component: Screen }]);
    render(<RouterProvider router={router} />);
    expect(app.last('web_app_setup_back_button')).toEqual({ is_visible: false });
    const sheet = document.createElement('div');
    sheet.setAttribute('role', 'dialog');
    sheet.dataset.state = 'open';
    const escaped = vi.fn();
    document.addEventListener('keydown', (e) => { if (e.key === 'Escape') escaped(); }, { once: true });
    await act(async () => { document.body.append(sheet); await Promise.resolve(); });
    expect(app.last('web_app_setup_back_button')).toEqual({ is_visible: true });
    app.emit('back_button_pressed');
    expect(escaped).toHaveBeenCalledTimes(1);
    await act(async () => { sheet.remove(); await Promise.resolve(); });
    expect(app.last('web_app_setup_back_button')).toEqual({ is_visible: false });
  });

  it('в шторку перешли из другой шторки: возвращает к ней, а не закрывает', async () => {
    const app = telegram();
    api();
    window.history.replaceState(null, '', LAUNCH);
    await startInTelegram();
    const router = createMemoryRouter([{ path: '*', Component: Screen }], { initialEntries: ['/?title=1', { pathname: '/', search: '?title=2', state: { fromSheet: true } }] });
    window.history.replaceState({ idx: 1 }, '');
    render(<RouterProvider router={router} />);
    const sheet = document.createElement('div');
    sheet.setAttribute('role', 'dialog');
    sheet.dataset.state = 'open';
    document.body.append(sheet);
    await act(async () => { app.emit('back_button_pressed'); await Promise.resolve(); });
    expect(router.state.location.search).toBe('?title=1');
    sheet.remove();
  });
});
