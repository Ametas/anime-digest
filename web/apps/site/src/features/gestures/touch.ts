/** Основной указатель — палец: клавиатуры и точного курсора под рукой нет. */
export const hasTouch = () => typeof window.matchMedia === 'function' && window.matchMedia('(pointer: coarse)').matches;
