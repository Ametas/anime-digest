import { createContext, useContext, useEffect, useRef } from 'react';
import type { ReverseSwipe } from '../../hooks/useSwipe';

/** Как содержимое сообщает шторке, что его можно раскрыть на весь экран. */
export const SheetExpand = createContext<((expand: ReverseSwipe | null) => void) | null>(null);

/**
 * Содержимое шторки умеет раскрываться в страницу: шторка начинает отзываться на свайп по тачпаду справа налево (навстречу закрытию). `go` обычно ведёт
 * роутером с `viewTransition`: тогда карточка вырастает из шторки в страницу (имена перехода — в `Sheet.module.css`). Вне шторки ничего не делает.
 */
export function useSheetExpand(expand: ReverseSwipe): void {
  const register = useContext(SheetExpand);
  const latest = useRef(expand);
  useEffect(() => { latest.current = expand; });
  useEffect(() => {
    if (!register) return;
    register({ prepare: () => latest.current.prepare?.(), go: () => latest.current.go() });
    return () => register(null);
  }, [register]);
}
