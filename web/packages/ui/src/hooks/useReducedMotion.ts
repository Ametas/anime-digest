/** Система просит «уменьшить движение» (читается при вызове: настройку на лету не отслеживаем). */
export function reducedMotion(): boolean {
  return typeof window !== 'undefined' && typeof window.matchMedia === 'function' && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
}
