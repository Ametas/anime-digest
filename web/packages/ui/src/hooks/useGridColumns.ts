import { useCallback, useState } from 'react';

/**
 * Сколько колонок сейчас в CSS-сетке: читается из вычисленного `grid-template-columns` и обновляется при изменении размера.
 * Нужен, чтобы вставить блок на всю ширину под строкой сетки, в которой лежит выбранная карточка. Вне браузера с вёрсткой (тесты) — 1.
 * Возвращает число и ref для элемента сетки.
 */
export function useGridColumns(): [number, (el: HTMLElement | null) => void | (() => void)] {
  const [columns, setColumns] = useState(1);
  const ref = useCallback((el: HTMLElement | null) => {
    if (!el) return;
    const read = () => setColumns(Math.max(1, getComputedStyle(el).gridTemplateColumns.split(/\s+/).filter((c) => /^[\d.]+px$/.test(c)).length));
    read();
    const observer = new ResizeObserver(read);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return [columns, ref];
}
