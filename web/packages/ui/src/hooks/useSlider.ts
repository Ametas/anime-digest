import { type RefObject, useLayoutEffect } from 'react';

/**
 * Скользящий индикатор: «пилюля» или подчёркивание перетекает к выбранной кнопке ряда. Хук мерит выбранный элемент (`activeSelector`) внутри `ref`
 * (тот должен быть `position: relative`) и пишет `--sl-x`, `--sl-y`, `--sl-w`, `--sl-h`, `--sl-o` — по ним рисует индикатор сам компонент.
 * Из нескольких подходящих берётся первый показанный: элемент со `display: none` (например, раздел, спрятанный в меню «Ещё» на узком экране)
 * пропускается, и индикатор встаёт на следующий подходящий.
 * Первая расстановка мгновенная (атрибут `data-ready` включает переход только после неё); пересчёт — при смене `key`, при изменении размеров ряда и его
 * кнопок (догрузился шрифт) и когда кнопки появились или пропали: ряд во всю ширину своего размера при этом не меняет.
 */
export function useSlider(ref: RefObject<HTMLElement | null>, activeSelector: string, key: unknown): void {
  useLayoutEffect(() => {
    const root = ref.current;
    if (!root) return;
    const place = () => {
      const el = [...root.querySelectorAll<HTMLElement>(activeSelector)].find((e) => getComputedStyle(e).display !== 'none');
      if (!el) { root.style.setProperty('--sl-o', '0'); return; }
      root.style.setProperty('--sl-x', `${el.offsetLeft}px`);
      root.style.setProperty('--sl-y', `${el.offsetTop}px`);
      root.style.setProperty('--sl-w', `${el.offsetWidth}px`);
      root.style.setProperty('--sl-h', `${el.offsetHeight}px`);
      root.style.setProperty('--sl-o', '1');
    };
    place();
    const raf = requestAnimationFrame(() => root.setAttribute('data-ready', ''));
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(place);
    const watch = () => {
      observer?.disconnect();
      observer?.observe(root);
      for (const child of root.children) observer?.observe(child);
    };
    watch();
    // выбранный элемент меняет `data-state` (Radix) или `aria-current` (ссылки роутера) сам: индикатор следует за ним без передачи значения в хук
    const mutations = new MutationObserver((records) => {
      if (records.some((r) => r.type === 'childList')) watch();
      place();
    });
    mutations.observe(root, { childList: true, attributes: true, attributeFilter: ['data-state', 'aria-current'], subtree: true });
    window.addEventListener('resize', place);
    return () => {
      cancelAnimationFrame(raf);
      observer?.disconnect();
      mutations.disconnect();
      window.removeEventListener('resize', place);
    };
  }, [ref, activeSelector, key]);
}
