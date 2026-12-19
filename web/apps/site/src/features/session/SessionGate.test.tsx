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
});
