import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { cleanup, renderHook } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { sheetContent, useTouchSheetPreload } from './loadContent';

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function mount(connection: object) {
  const client = new QueryClient();
  const prefetch = vi.spyOn(client, 'prefetchQuery').mockResolvedValue(undefined);
  const cancel = vi.fn();
  let idle!: () => void;
  vi.stubGlobal('navigator', { connection });
  vi.stubGlobal('matchMedia', () => ({ matches: true }));
  vi.stubGlobal('requestIdleCallback', (callback: () => void) => { idle = callback; return 7; });
  vi.stubGlobal('cancelIdleCallback', cancel);
  const { unmount } = renderHook(useTouchSheetPreload, {
    wrapper: ({ children }) => <QueryClientProvider client={client}>{children}</QueryClientProvider>,
  });
  return { idle, prefetch, cancel, unmount };
}

it('на сенсорном экране откладывает загрузку модуля до свободного времени', () => {
  const { idle, prefetch } = mount({ effectiveType: '4g' });
  expect(prefetch).not.toHaveBeenCalled();
  idle();
  expect(prefetch).toHaveBeenCalledWith(sheetContent);
});

it.each([{ saveData: true }, { effectiveType: '3g' }])('не расходует трафик при %o', (connection) => {
  const { idle, prefetch } = mount(connection);
  idle();
  expect(prefetch).not.toHaveBeenCalled();
});

it('при уходе со страницы отменяет отложенную загрузку', () => {
  const { cancel, unmount } = mount({});
  unmount();
  expect(cancel).toHaveBeenCalledWith(7);
});
