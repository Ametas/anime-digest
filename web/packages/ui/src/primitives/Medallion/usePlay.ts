import { type RefObject, useLayoutEffect } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';

const SETTLE = 120;
/** После закрытия затемнение уходит из-под указателя, и браузер сообщает о «наведении», которого не было: столько его не слушаем. */
const RETURN = 500;

/** Останавливает сценарий: слои, которые ещё движутся, плавно возвращаются в покой из текущего положения. */
function settle(root: HTMLElement) {
  if (root.dataset.play === undefined) return;
  const parts = [...root.querySelectorAll<HTMLElement | SVGElement>('[data-part]')];
  const still = typeof HTMLElement.prototype.animate !== 'function' || reducedMotion();
  const now = (el: Element) => { const { transform, opacity } = getComputedStyle(el); return { transform, opacity }; };
  const before = still ? [] : parts.map(now);
  delete root.dataset.play;
  before.forEach((from, i) => {
    const el = parts[i]!;
    const rest = now(el);
    if (from.transform !== rest.transform || from.opacity !== rest.opacity) el.animate([from, rest], { duration: SETTLE, easing: 'ease-out' });
  });
}

/**
 * Когда играть сценарий награды: атрибут `data-play` включает анимации в CSS. В списке (`preview`) — один раз, пока указатель на карточке (`li`) или
 * её кнопка в фокусе с клавиатуры; во всплывающей карточке (`reveal`) — один раз после открытия. Прокрутка и касание ничего не запускают.
 */
export function usePlay(ref: RefObject<HTMLElement | null>, motion?: 'preview' | 'reveal', returning = false) {
  useLayoutEffect(() => {
    const root = ref.current;
    if (!root || motion !== 'reveal') return;
    if (returning) settle(root);
    else root.dataset.play = '';
  }, [ref, motion, returning]);

  useLayoutEffect(() => {
    const root = ref.current;
    const card = root?.closest('li');
    if (!root || !card || motion !== 'preview') return;
    let over = false;
    let focused = false;
    // карточку открыли: до возврата фокуса на неё превью молчит
    let opened = false;
    let quietUntil = 0;
    const sync = () => {
      if ((over || focused) && !opened) root.dataset.play = '';
      else settle(root);
    };
    const on = {
      pointerenter: (e: Event) => {
        if ((e as PointerEvent).pointerType === 'touch' || opened || performance.now() < quietUntil) return;
        over = true;
        sync();
      },
      pointerleave: () => { over = false; sync(); },
      focusin: (e: Event) => {
        const back = opened;
        opened = false;
        focused = !back && (e.target as Element).matches(':focus-visible');
        if (back) quietUntil = performance.now() + RETURN;
        else sync();
      },
      focusout: () => { focused = false; sync(); },
      click: () => { opened = true; sync(); },
    };
    const entries = Object.entries(on);
    entries.forEach(([type, fn]) => card.addEventListener(type, fn));
    return () => entries.forEach(([type, fn]) => card.removeEventListener(type, fn));
  }, [ref, motion]);
}
