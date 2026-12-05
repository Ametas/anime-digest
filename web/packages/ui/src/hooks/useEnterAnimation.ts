import { useEffect } from 'react';

/**
 * Включает анимацию входа экрана: `data-enter` у `<html>` держится 1.6 с, пока блоки с `data-rise` (см. `useRise`) выезжают по очереди.
 * Блоки, появившиеся позже (подгрузка списка), уже не прыгают. `key` меняется при смене экрана: отсчёт начинается заново.
 */
export function useEnterAnimation(key: string): void {
  useEffect(() => {
    const root = document.documentElement;
    root.dataset.enter = '';
    const timer = window.setTimeout(() => root.removeAttribute('data-enter'), 1600);
    return () => window.clearTimeout(timer);
  }, [key]);
}
