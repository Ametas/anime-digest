import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider, focusManager, onlineManager } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import { useEffect } from 'react';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { SessionGate } from './SessionGate';

/** Гостевая страница, которая считает свои монтирования: перемонтирование = страница «загрузилась заново». */
const mounts = vi.fn();
function Guest() {
  useEffect(() => mounts(), []);
  return <p>гость</p>;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  focusManager.setFocused(undefined);
  onlineManager.setOnline(true);
});

describe('SessionGate', () => {
  it('гость не теряет страницу при возврате на вкладку и восстановлении сети', async () => {
    const calls = vi.fn();
    vi.stubGlobal('fetch', async () => {
      calls();
      return new Response('{}', { status: 401, headers: { 'content-type': 'application/problem+json' } });
    });
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    // staleTime профиля — минута; ноль здесь, чтобы фокус точно считался поводом перезапросить, будь он разрешён
    const client = new QueryClient({ defaultOptions: { queries: { staleTime: 0 } } });
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={client}>
          <SessionGate guest={<Guest />}><p>кабинет</p></SessionGate>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    expect(await screen.findByText('гость')).toBeInTheDocument();
    expect(calls).toHaveBeenCalledTimes(1);
    expect(mounts).toHaveBeenCalledTimes(1);

    act(() => {
      focusManager.setFocused(false);
      focusManager.setFocused(true);
      onlineManager.setOnline(false);
      onlineManager.setOnline(true);
    });
    await act(() => new Promise((r) => setTimeout(r, 20)));
    expect(calls).toHaveBeenCalledTimes(1);
    expect(mounts).toHaveBeenCalledTimes(1);
    expect(screen.getByText('гость')).toBeInTheDocument();
  });

  it('вошедшего по английской ссылке для гостей переводит на его адрес', async () => {
    window.history.replaceState(null, '', '/en/anime/7?x=1');
    const replace = vi.fn();
    vi.stubGlobal('location', { ...window.location, pathname: '/en/anime/7', search: '?x=1', hash: '', origin: window.location.origin, replace });
    vi.stubGlobal('fetch', async () => new Response(JSON.stringify({ user_id: 1, language: 'ru' }), { headers: { 'content-type': 'application/json' } }));
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={new QueryClient()}>
          <SessionGate guest={<Guest />}><p>кабинет</p></SessionGate>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith(`${window.location.origin}/anime/7?x=1`));
    expect(screen.queryByText('кабинет')).toBeNull();
    window.history.replaceState(null, '', '/');
  });

  it('гостя с иностранным браузером переводит на английскую страницу, русского текста не показывая', async () => {
    const replace = vi.fn();
    vi.stubGlobal('location', { ...window.location, pathname: '/anime/7', search: '?x=1', hash: '', origin: window.location.origin, replace });
    vi.stubGlobal('navigator', { languages: ['de-DE', 'en'], userAgent: 'Mozilla/5.0 Chrome/143', webdriver: false, onLine: true });
    vi.spyOn(Intl, 'DateTimeFormat').mockReturnValue({ resolvedOptions: () => ({ timeZone: 'Europe/Berlin' }) } as never);
    vi.stubGlobal('fetch', async () => new Response('{}', { status: 401, headers: { 'content-type': 'application/problem+json' } }));
    const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
    render(
      <I18nextProvider i18n={i18n}>
        <QueryClientProvider client={new QueryClient()}>
          <SessionGate guest={<Guest />}><p>кабинет</p></SessionGate>
        </QueryClientProvider>
      </I18nextProvider>,
    );
    await vi.waitFor(() => expect(replace).toHaveBeenCalledWith(`${window.location.origin}/en/anime/7?x=1`));
    expect(screen.queryByText('гость')).toBeNull();
    expect(sessionStorage.getItem('language-moved')).toBe('1');
    sessionStorage.clear();
  });
});
