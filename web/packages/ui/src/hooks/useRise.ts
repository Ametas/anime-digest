import { type CSSProperties, useState } from 'react';

let counter = 0;
const MAX_STEP = 16;

/** Начать отсчёт очереди появления заново: вызывается при смене экрана, чтобы блоки нового экрана выезжали с нуля. */
export function resetRise(): void {
  counter = 0;
}

export interface RiseProps {
  'data-rise': '';
  style: CSSProperties;
}

/**
 * Появление блока при входе на экран: поднимается на 22px с проявлением, каждый следующий блок на 45 мс позже (очередь до 16-го).
 * Анимация идёт, только пока у `<html>` стоит `data-enter` (его ставит каркас на 1.6 с после смены экрана): блоки, появившиеся позже
 * (подгрузка списка, раскрытие), не прыгают. Номер в очереди берётся при монтировании.
 */
export function useRise(): RiseProps {
  const [step] = useState(() => Math.min(counter++, MAX_STEP));
  return { 'data-rise': '', style: { '--i': step } as CSSProperties };
}
