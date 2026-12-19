import clsx from 'clsx';
import { type CSSProperties, type HTMLAttributes, useEffect, useRef, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';
import styles from './Appear.module.css';

export interface AppearProps extends HTMLAttributes<HTMLDivElement> {
  /** Задержка появления, мс: соседние блоки выезжают лесенкой. */
  delay?: number;
  /** Блок впервые показался (например, запустить в нём сценку). При «уменьшить движение» — сразу после монтирования. */
  onShown?: () => void;
}

/**
 * Блок, который проявляется и чуть всплывает, когда впервые попадает в окно при прокрутке (один раз). Без `IntersectionObserver`
 * и при «уменьшить движение» виден сразу. Для длинных страниц-рассказов; экраны приложения появляются очередью `useRise`.
 */
export function Appear({ delay = 0, onShown, className, style, children, ...rest }: AppearProps) {
  const ref = useRef<HTMLDivElement>(null);
  const shownCb = useRef(onShown);
  useEffect(() => { shownCb.current = onShown; });
  const [shown, setShown] = useState(() => reducedMotion() || typeof IntersectionObserver === 'undefined');
  useEffect(() => {
    if (shown) shownCb.current?.();
  }, [shown]);
  useEffect(() => {
    const el = ref.current;
    if (shown || !el) return;
    const io = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        setShown(true);
        io.disconnect();
      }
    }, { rootMargin: '0px 0px -8% 0px' });
    io.observe(el);
    return () => io.disconnect();
  }, [shown]);
  return (
    <div ref={ref} className={clsx(styles.appear, className)} data-shown={shown || undefined} style={{ '--delay': `${delay}ms`, ...style } as CSSProperties} {...rest}>
      {children}
    </div>
  );
}
