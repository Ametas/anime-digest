import { ChevronLeft, ChevronRight } from 'lucide-react';
import { Children, type ReactNode, useCallback, useRef, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';
import { Button } from '../Button';
import styles from './Carousel.module.css';

export interface CarouselProps {
  /** Что за ряд (скринридеру): «Тайтлы франшизы». */
  label: string;
  prevLabel: string;
  nextLabel: string;
  /** Заголовок ряда с кнопками прокрутки справа, вместо стрелок поверх слайдов. */
  heading?: ReactNode;
  /** Слайды: элементы `<li>`; ширину слайда задаёт `--slide` (по умолчанию 11rem). */
  children: ReactNode;
  className?: string;
}

/**
 * Слайдер на нативной прокрутке (`scroll-snap`): тачпад и палец работают как везде, кнопки листают на ширину окна.
 * Кнопка у края выключается, когда листать больше некуда.
 */
export function Carousel({ label, prevLabel, nextLabel, heading, children, className }: CarouselProps) {
  const track = useRef<HTMLUListElement | null>(null);
  const [edge, setEdge] = useState({ start: true, end: true });
  const measure = useCallback(() => {
    const el = track.current;
    if (!el) return;
    setEdge({ start: el.scrollLeft <= 1, end: el.scrollLeft + el.clientWidth >= el.scrollWidth - 1 });
  }, []);
  const count = Children.count(children);
  const ref = useCallback((el: HTMLUListElement | null) => {
    track.current = el;
    if (!el || !count) return;
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [measure, count]);
  const page = (direction: 1 | -1) => track.current?.scrollBy({ left: direction * track.current.clientWidth * 0.85, behavior: reducedMotion() ? 'auto' : 'smooth' });
  const size = heading ? 'iconSm' : 'icon';
  const controls = (
    <div className={heading ? styles.controls : styles.nav}>
      <Button size={size} aria-label={prevLabel} disabled={edge.start} onClick={() => page(-1)}><ChevronLeft aria-hidden="true" size={18} /></Button>
      <Button size={size} aria-label={nextLabel} disabled={edge.end} onClick={() => page(1)}><ChevronRight aria-hidden="true" size={18} /></Button>
    </div>
  );
  return (
    <div role="group" aria-roledescription="carousel" aria-label={label} className={className ? `${styles.root} ${className}` : styles.root}>
      {heading && <div className={styles.heading}>{heading}{!(edge.start && edge.end) && controls}</div>}
      <ul ref={ref} className={styles.track} onScroll={measure}>{children}</ul>
      {!heading && controls}
    </div>
  );
}
