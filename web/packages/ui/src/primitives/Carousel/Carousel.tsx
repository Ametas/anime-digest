import { ChevronLeft, ChevronRight } from 'lucide-react';
import { type ReactNode, useCallback, useRef, useState } from 'react';
import { reducedMotion } from '../../hooks/useReducedMotion';
import { Button } from '../Button';
import styles from './Carousel.module.css';

export interface CarouselProps {
  /** Что за ряд (скринридеру): «Тайтлы франшизы». */
  label: string;
  prevLabel: string;
  nextLabel: string;
  /** Слайды: элементы `<li>`; ширину слайда задаёт `--slide` (по умолчанию 11rem). */
  children: ReactNode;
  className?: string;
}

/**
 * Слайдер на нативной прокрутке (`scroll-snap`): тачпад и палец работают как везде, кнопки листают на ширину окна.
 * Кнопка у края выключается, когда листать больше некуда.
 */
export function Carousel({ label, prevLabel, nextLabel, children, className }: CarouselProps) {
  const track = useRef<HTMLUListElement | null>(null);
  const [edge, setEdge] = useState({ start: true, end: true });
  const measure = useCallback(() => {
    const el = track.current;
    if (!el) return;
    setEdge({ start: el.scrollLeft <= 1, end: el.scrollLeft + el.clientWidth >= el.scrollWidth - 1 });
  }, []);
  const ref = useCallback((el: HTMLUListElement | null) => {
    track.current = el;
    if (!el) return;
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [measure]);
  const page = (direction: 1 | -1) => track.current?.scrollBy({ left: direction * track.current.clientWidth * 0.85, behavior: reducedMotion() ? 'auto' : 'smooth' });
  return (
    <div role="group" aria-roledescription="carousel" aria-label={label} className={className ? `${styles.root} ${className}` : styles.root}>
      <ul ref={ref} className={styles.track} onScroll={measure}>{children}</ul>
      <div className={styles.nav}>
        <Button size="icon" aria-label={prevLabel} disabled={edge.start} onClick={() => page(-1)}><ChevronLeft aria-hidden="true" size={18} /></Button>
        <Button size="icon" aria-label={nextLabel} disabled={edge.end} onClick={() => page(1)}><ChevronRight aria-hidden="true" size={18} /></Button>
      </div>
    </div>
  );
}
