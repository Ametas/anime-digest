import { commonResources, createI18n } from '@anime-hub/i18n';
import { act, render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { isChunkError, pendingChunks, recoverStuck, reloadOnce, STUCK_MS } from './chunkRecovery';
import { RouteError } from './RouteError';
import { RootShell } from './RouteProgress';

beforeEach(() => window.sessionStorage.clear());
afterEach(() => vi.restoreAllMocks());

describe('isChunkError', () => {
  it.each([
    'Failed to fetch dynamically imported module: https://x/assets/diary-D.js',
    'error loading dynamically imported module: https://x/a.js',
    'Importing a module script failed.',
    'Failed to load module script: Expected a JavaScript module script',
    'Unable to preload CSS for /assets/a.css',
  ])('%s — сбой чанка', (message) => expect(isChunkError(new TypeError(message))).toBe(true));

  it('обычная ошибка кода — не сбой чанка', () => {
    expect(isChunkError(new Error('x is undefined'))).toBe(false);
    expect(isChunkError(undefined)).toBe(false);
  });
});

describe('reloadOnce', () => {
  it('перезагружает один раз и не зацикливает: повтор сразу после — отказ, через время — снова можно', () => {
    const reload = vi.fn();
    expect(reloadOnce(1_000_000, reload)).toBe(true);
    expect(reloadOnce(1_005_000, reload)).toBe(false);
    expect(reloadOnce(1_020_000, reload)).toBe(true);
    expect(reload).toHaveBeenCalledTimes(2);
  });
});

async function renderError(error: Error) {
  const i18n = await createI18n({ ru: { ...commonResources.ru } });
  const router = createMemoryRouter([{ path: '/', errorElement: <RouteError />, loader: () => { throw error; }, Component: () => null }]);
  return render(<I18nextProvider i18n={i18n}><RouterProvider router={router} /></I18nextProvider>);
}

describe('RouteError', () => {
  it('сбой чанка: перезагрузка без текста на экране', async () => {
    const reload = vi.fn();
    vi.stubGlobal('location', { ...window.location, reload });
    const { container } = await renderError(new TypeError('Failed to fetch dynamically imported module: /a.js'));
    await vi.waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
    expect(container.textContent).toBe('');
    vi.unstubAllGlobals();
  });

  it('повторный сбой сразу после перезагрузки и любая другая ошибка — понятное сообщение с кнопкой, без трассировки', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    await renderError(new Error('boom: внутренняя деталь'));
    expect((await screen.findByRole('alert')).textContent).toContain('Что-то пошло не так');
    expect(screen.getByRole('button', { name: 'Обновить страницу' })).toBeTruthy();
    expect(screen.queryByText(/внутренняя деталь/)).toBeNull();
  });
});

describe('зависший файл раздела', () => {
  afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); document.head.replaceChildren(); });

  it('находит запрошенное, но не полученное', () => {
    for (const [rel, href] of [['modulepreload', '/assets/a.js'], ['modulepreload', '/assets/b.js'], ['stylesheet', '/c.css']]) {
      document.head.append(Object.assign(document.createElement('link'), { rel, href }));
    }
    const at = (path: string) => new URL(path, window.location.href).href;
    expect(pendingChunks(document, [{ name: at('/assets/a.js') }])).toEqual([at('/assets/b.js')]);
  });

  it('качает мимо кеша и перезагружает, даже если скачать не вышло', async () => {
    const fetcher = vi.fn().mockRejectedValue(new Error('нет сети'));
    vi.stubGlobal('fetch', fetcher);
    const reload = vi.fn();
    expect(await recoverStuck(['/assets/b.js'], reload)).toBe(true);
    expect(fetcher).toHaveBeenCalledWith('/assets/b.js', expect.objectContaining({ cache: 'reload' }));
    // не помогло: второй раз сразу говорим об этом, а не перезагружаем по кругу
    expect(await recoverStuck(['/assets/b.js'], reload)).toBe(false);
    expect(reload).toHaveBeenCalledTimes(1);
    expect(fetcher).toHaveBeenCalledTimes(1);
  });

  it('полоса загрузки не вечная: сначала починка, а сразу после неё сообщение', async () => {
    vi.useFakeTimers();
    const reload = vi.fn();
    vi.stubGlobal('location', { ...window.location, reload });
    const i18n = await createI18n({ ru: { ...commonResources.ru } });
    const open = async () => {
      const router = createMemoryRouter([{ Component: RootShell, children: [{ path: '/', element: 'обзор' }, { path: '/tags', lazy: () => new Promise<never>(() => {}) }] }]);
      const view = render(<I18nextProvider i18n={i18n}><RouterProvider router={router} /></I18nextProvider>);
      await act(async () => { void router.navigate('/tags'); await vi.advanceTimersByTimeAsync(0); });
      await act(() => vi.advanceTimersByTimeAsync(STUCK_MS - 100));
      expect(screen.getByRole('progressbar')).toBeTruthy();
      await act(() => vi.advanceTimersByTimeAsync(200));
      return view;
    };
    (await open()).unmount();
    expect(reload).toHaveBeenCalledTimes(1);
    await open();
    expect(reload).toHaveBeenCalledTimes(1);
    expect(screen.getByRole('alert').textContent).toContain('Что-то пошло не так');
  });
});
