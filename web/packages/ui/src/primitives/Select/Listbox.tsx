import { observeElementRect, useVirtualizer } from '@tanstack/react-virtual';
import { Check } from 'lucide-react';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { SelectOption } from './Select';
import styles from './Select.module.css';

/** Высота однострочного пункта и предел высоты списка (px): по ним считается начальный размер окна до первого замера. */
export const ITEM_HEIGHT = 40;
export const LIST_MAX = 352;

interface Props {
  id: string;
  labelledBy: string;
  options: readonly SelectOption[];
  value: string;
  /** Пункт под курсором или стрелками; DOM-фокус остаётся на кнопке, список читают через `aria-activedescendant`. */
  active: number;
  onActive: (index: number) => void;
  onChoose: (index: number) => void;
}

/** Сколько самых длинных названий задают ширину списка: одно по числу букв не всегда самое широкое. */
const SIZERS = 3;

export const optionId = (listId: string, index: number) => `${listId}-${index}`;

/**
 * Список с виртуализацией: в дереве только видимые пункты и небольшой запас, поэтому тысяча жанров или тайтлов открывается так же быстро, как три.
 * Ширина — по самому длинному названию, хотя пункта может не быть в дереве; что не влезло в экран, переносится, а не обрезается.
 * Активный пункт всегда прокручивается в видимую зону; при открытии выбранный стоит по центру.
 */
export function Listbox({ id, labelledBy, options, value, active, onActive, onChoose }: Props) {
  const scroller = useRef<HTMLDivElement | null>(null);
  const first = useRef(true);
  // подсветка плавно переезжает между пунктами, но при открытии сразу встаёт на выбранный
  const [ready, setReady] = useState(false);
  const virtualizer = useVirtualizer({
    count: options.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ITEM_HEIGHT,
    // длинное название занимает несколько строк; без вёрстки (тесты) высота обычная
    measureElement: (el) => (el as HTMLElement).offsetHeight || ITEM_HEIGHT,
    overscan: 6,
    // до первого замера (и там, где вёрстки нет, например в тестах) окно считается по высоте списка
    initialRect: { width: 0, height: Math.min(options.length * ITEM_HEIGHT, LIST_MAX) },
    // нулевой замер (вёрстки нет или список скрыт) не затирает начальный размер окна
    observeElementRect: (instance, cb) => observeElementRect(instance, (rect) => { if (rect.height > 0) cb(rect); }),
  });
  useEffect(() => {
    virtualizer.scrollToIndex(active, { align: first.current ? 'center' : 'auto' });
    first.current = false;
    const frame = requestAnimationFrame(() => setReady(true));
    return () => cancelAnimationFrame(frame);
  }, [active, virtualizer]);
  const longest = useMemo(() => options.map((o) => o.label).sort((a, b) => b.length - a.length).slice(0, SIZERS), [options]);
  const lit = virtualizer.measurementsCache[active];
  return (
    // фокус остаётся на кнопке: нажатие по списку (в том числе по полосе прокрутки) его не забирает
    <div ref={scroller} role="presentation" className={styles.scroll} onMouseDown={(e) => e.preventDefault()}>
      <div role="listbox" id={id} aria-labelledby={labelledBy} className={styles.list} style={{ height: virtualizer.getTotalSize() }} data-ready={ready || undefined}>
        <div aria-hidden="true" className={styles.glide} style={{ height: lit?.size ?? ITEM_HEIGHT, transform: `translateY(${lit?.start ?? active * ITEM_HEIGHT}px)` }} />
        <div aria-hidden="true" className={styles.sizer}>{longest.map((text, i) => <span key={i}>{text}</span>)}</div>
        {virtualizer.getVirtualItems().map((row) => {
          const option = options[row.index]!;
          const selected = option.value === value;
          return (
            <div
              key={option.value}
              role="option"
              id={optionId(id, row.index)}
              aria-selected={selected}
              aria-setsize={options.length}
              aria-posinset={row.index + 1}
              data-active={row.index === active || undefined}
              ref={virtualizer.measureElement}
              data-index={row.index}
              className={styles.option}
              style={{ transform: `translateY(${row.start}px)` }}
              // пункты не берут фокус (он на кнопке); `tabIndex=-1` и клавиши нужны только как запасной путь, основной — клавиатура кнопки
              tabIndex={-1}
              onPointerMove={() => row.index !== active && onActive(row.index)}
              onClick={() => onChoose(row.index)}
              onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') onChoose(row.index); }}
            >
              <span className={styles.text}>{option.label}</span>
              {selected && <Check aria-hidden="true" size={16} className={styles.check} />}
            </div>
          );
        })}
      </div>
    </div>
  );
}
