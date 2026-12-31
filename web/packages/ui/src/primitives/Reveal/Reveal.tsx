import { memo, type ReactNode, type TransitionEvent, useEffect, useRef, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';
import styles from './Reveal.module.css';

export interface RevealProps {
  open: boolean;
  /** Что раскрывается. Остаётся на экране, пока блок сворачивается, даже если снаружи его уже убрали. */
  children: ReactNode;
  /** Раскрытие началось (блок ещё свёрнут): можно заранее прокрутить окно, не дожидаясь конца анимации. */
  onOpening?: () => void;
  /** Блок раскрыт целиком (после анимации; без анимации — сразу после появления). */
  onOpened?: () => void;
  /** Блок свёрнут и убран из дерева. */
  onExited?: () => void;
  /** Открытый с самого начала появляется уже раскрытым: выезжает только то, что открыли потом. */
  still?: boolean;
  className?: string;
}

/** Пока блок сворачивается, в нём остаётся то, что было: снаружи этого содержимого уже может не быть. */
const Kept = memo(function Kept({ children }: { open: boolean; children: ReactNode }) { return children; }, (_, next) => !next.open);

/** Фазы блока: смонтирован свёрнутым → раскрывается → раскрыт → сворачивается → убран. */
type Phase = 'entering' | 'open' | 'leaving' | 'closed';

/** На случай, если браузер не пришлёт `transitionend` (вкладка в фоне): сворачивание всё равно закончится. */
const FALLBACK_MS = 800;

/**
 * Блок, который выезжает по высоте и сворачивается обратно (`grid-template-rows: 0fr → 1fr`, высота содержимого заранее не нужна).
 * Монтируется свёрнутым и раскрывается на следующем кадре, поэтому анимация играет и при первом появлении; убирается из дерева после
 * сворачивания. Кнопка-открывалка у вызывающего (`aria-expanded`). При «уменьшить движение» фазы меняются без перехода.
 */
export function Reveal({ open, children, onOpening, onOpened, onExited, still = false, className }: RevealProps) {
  const [phase, setPhase] = useState<Phase>(!open ? 'closed' : still ? 'open' : 'entering');
  // раскрылся до конца: содержимое больше не обрезаем, иначе срезались бы обводка фокуса и подсветка строк
  const [settled, setSettled] = useState(still);
  const [wasOpen, setWasOpen] = useState(open);
  // смена `open` — следующая фаза определяется прямо в рендере (производное состояние), без эффекта
  if (open !== wasOpen) {
    setWasOpen(open);
    setSettled(false);
    setPhase(open ? 'entering' : phase === 'closed' || reducedMotion() ? 'closed' : 'leaving');
  }

  const callbacks = useRef({ onOpening, onOpened, onExited });
  useEffect(() => { callbacks.current = { onOpening, onOpened, onExited }; });

  // следующий кадр после монтирования свёрнутым: раскрываем
  useEffect(() => {
    if (phase !== 'entering') return;
    const frame = requestAnimationFrame(() => setPhase('open'));
    return () => cancelAnimationFrame(frame);
  }, [phase]);

  // страховка от потерянного `transitionend` при сворачивании
  useEffect(() => {
    if (phase !== 'leaving') return;
    const timer = setTimeout(() => setPhase('closed'), FALLBACK_MS);
    return () => clearTimeout(timer);
  }, [phase]);

  // уведомления о смене фазы (без анимации «раскрыт» объявляем сразу; с анимацией — по `transitionend`)
  const before = useRef(phase);
  useEffect(() => {
    const was = before.current;
    before.current = phase;
    if (phase === 'closed' && was !== 'closed') callbacks.current.onExited?.();
    if (phase === 'open' && was !== 'open') {
      callbacks.current.onOpening?.();
      if (reducedMotion()) callbacks.current.onOpened?.();
    }
  }, [phase]);

  const onTransitionEnd = (e: TransitionEvent<HTMLDivElement>) => {
    if (e.target !== e.currentTarget || e.propertyName !== 'grid-template-rows') return;
    if (phase === 'open') { setSettled(true); callbacks.current.onOpened?.(); }
    if (phase === 'leaving') setPhase('closed');
  };

  if (phase === 'closed') return null;
  return (
    <div className={className ? `${styles.reveal} ${className}` : styles.reveal} data-open={phase === 'open' || undefined} data-settled={(phase === 'open' && settled) || undefined} onTransitionEnd={onTransitionEnd}>
      <div className={styles.inner}><Kept open={open}>{children}</Kept></div>
    </div>
  );
}
