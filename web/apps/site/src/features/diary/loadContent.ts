import { queryOptions, useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { preload } from '../../preload';

const loadContent = () => import('./SheetContent');

export const sheetContent = queryOptions({
  queryKey: ['sheet-content'],
  queryFn: loadContent,
  networkMode: 'always',
  staleTime: Infinity,
  retry: false,
});

function prepare() {
  preload(loadContent);
}

export const sheetIntent = { onPointerEnter: prepare, onFocus: prepare };

/** На сенсорном экране нет наведения. Ждём свободного времени после показа непустого списка. */
export function useTouchSheetPreload() {
  const client = useQueryClient();
  useEffect(() => {
    if (!window.matchMedia('(hover: none) and (pointer: coarse)').matches) return;
    const run = () => preload(() => client.prefetchQuery(sheetContent));
    if (typeof window.requestIdleCallback === 'function') {
      const idle = window.requestIdleCallback(run);
      return () => window.cancelIdleCallback(idle);
    }
    const timer = window.setTimeout(run, 300);
    return () => window.clearTimeout(timer);
  }, [client]);
}
