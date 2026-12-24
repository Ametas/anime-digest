import { useEffect } from 'react';
import { reducedMotion } from './useReducedMotion';

const TARGET = 'button, a[href], [role="button"], summary';
/** Раньше этого волну не показываем: палец мог лечь, чтобы прокрутить. */
const DELAY_MS = 70;
/** Дальше палец ведут, а не нажимают. */
const SLOP = 10;
/** Короткое касание тоже должно успеть показаться. */
const SHOW_MS = 160;
const FADE_MS = 300;

/** Что нажимается на самом деле: растянутая кнопка (`data-stretch`) срабатывает по всей карточке, значит, и отвечает вся карточка. */
function surfaceOf(el: HTMLElement): HTMLElement {
  const card = 'stretch' in el.dataset ? el.offsetParent : null;
  return card instanceof HTMLElement && card !== document.body ? card : el;
}

/** Видимая часть элемента: карточка в карусели бывает срезана её краем, и волна не должна выходить за него. */
function clipOf(el: HTMLElement, box: DOMRect): string {
  let { top, right, bottom, left } = box;
  for (let p = el.parentElement; p && p !== document.body; p = p.parentElement) {
    if (getComputedStyle(p).overflow === 'visible') continue;
    const r = p.getBoundingClientRect();
    [top, right, bottom, left] = [Math.max(top, r.top), Math.min(right, r.right), Math.min(bottom, r.bottom), Math.max(left, r.left)];
  }
  return `inset(${top - box.top}px ${box.right - right}px ${box.bottom - bottom}px ${left - box.left}px)`;
}

/** Лежит ли элемент поверх страницы (меню, шторка): тогда и волна поверх, а от обычной карточки она уходит под меню. */
function floats(el: HTMLElement): boolean {
  for (let p: HTMLElement | null = el; p && p !== document.body; p = p.parentElement) if (getComputedStyle(p).position === 'fixed') return true;
  return false;
}

/** Волна от места касания. Рисуется слоем поверх страницы, а не внутри элемента: так она одна на все кнопки, карточки и строки. */
function draw(el: HTMLElement, x: number, y: number): HTMLElement {
  const surface = surfaceOf(el);
  const box = surface.getBoundingClientRect();
  const style = getComputedStyle(surface);
  const ink = document.createElement('span');
  ink.dataset.tapInk = '';
  if (floats(surface)) ink.dataset.over = '';
  if (surface !== el) ink.dataset.card = '';
  ink.setAttribute('aria-hidden', 'true');
  const [dx, dy] = [x - box.left, y - box.top];
  Object.assign(ink.style, { left: `${box.left}px`, top: `${box.top}px`, width: `${box.width}px`, height: `${box.height}px`, clipPath: clipOf(surface, box) });
  ink.style.borderRadius = style.borderRadius && style.borderRadius !== '0px' ? style.borderRadius : style.getPropertyValue('--row-radius').trim() || 'var(--r-md)';
  ink.style.setProperty('--x', `${dx}px`);
  ink.style.setProperty('--y', `${dy}px`);
  ink.style.setProperty('--d', `${2 * Math.hypot(Math.max(dx, box.width - dx), Math.max(dy, box.height - dy))}px`);
  document.body.append(ink);
  if (surface !== el && !reducedMotion()) surface.animate?.([{ scale: '1' }, { scale: '0.98' }, { scale: '1' }], { duration: 320, easing: 'ease-out' });
  return ink;
}

interface Press { el: HTMLElement; id: number; x: number; y: number; timer: number; ink?: HTMLElement; since: number }

/**
 * Отклик на касание для всего, что нажимается: один слушатель документа вместо стилей в каждом компоненте. Стандартную подсветку браузера выключает
 * `base.css`. Мыши не касается: у неё есть наведение.
 */
export function useTapEffects(): void {
  useEffect(() => {
    let press: Press | null = null;
    const show = (p: Press) => { p.ink = draw(p.el, p.x, p.y); p.since = performance.now(); };
    const hide = ({ ink, el }: Press, after: number) => {
      window.setTimeout(() => {
        if (!ink) return;
        // нажатие увело на другой экран: над ним волне делать нечего
        if (!el.isConnected) { ink.remove(); return; }
        ink.dataset.out = '';
        window.setTimeout(() => ink.remove(), FADE_MS);
      }, after);
    };
    const cancel = () => {
      if (!press) return;
      window.clearTimeout(press.timer);
      hide(press, 0);
      press = null;
    };
    const down = (e: PointerEvent) => {
      cancel();
      if (e.pointerType !== 'touch' || !e.isPrimary || !(e.target instanceof Element)) return;
      const el = e.target.closest<HTMLElement>(TARGET);
      if (!el || el.matches(':disabled, [aria-disabled="true"]')) return;
      const next: Press = { el, id: e.pointerId, x: e.clientX, y: e.clientY, timer: 0, since: 0 };
      next.timer = window.setTimeout(() => show(next), DELAY_MS);
      press = next;
    };
    const move = (e: PointerEvent) => {
      if (press && e.pointerId === press.id && Math.hypot(e.clientX - press.x, e.clientY - press.y) > SLOP) cancel();
    };
    const up = (e: PointerEvent) => {
      if (!press || e.pointerId !== press.id) return;
      const done = press;
      press = null;
      window.clearTimeout(done.timer);
      if (!done.ink) show(done);
      hide(done, Math.max(0, SHOW_MS - (performance.now() - done.since)));
    };
    // на этапе захвата: жесты останавливают всплытие своих событий
    const events = [['pointerdown', down], ['pointermove', move], ['pointerup', up], ['pointercancel', cancel]] as const;
    events.forEach(([name, listener]) => document.addEventListener(name, listener as EventListener, true));
    return () => {
      cancel();
      events.forEach(([name, listener]) => document.removeEventListener(name, listener as EventListener, true));
    };
  }, []);
}
