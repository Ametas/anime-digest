import clsx from 'clsx';
import { type HTMLAttributes, useLayoutEffect, useRef, useState } from 'react';
import styles from './AutoHeight.module.css';

/**
 * Блок, высота которого плавно следует за содержимым: смена вкладки, новый список или раскрытая подсказка не дёргают страницу.
 * Содержимое измеряет `ResizeObserver`; без него и при «уменьшить движение» — обычная высота без перехода. Сам ничего не прячет.
 */
export function AutoHeight({ className, style, children, ...rest }: HTMLAttributes<HTMLDivElement>) {
  const inner = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState<number | null>(null);
  useLayoutEffect(() => {
    const el = inner.current;
    if (!el || typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(() => setHeight(el.offsetHeight));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return (
    <div className={clsx(styles.outer, className)} style={{ height: height ?? undefined, ...style }} {...rest}>
      <div ref={inner} className={styles.inner}>{children}</div>
    </div>
  );
}
