import * as ToggleGroup from '@radix-ui/react-toggle-group';
import { useRef } from 'react';
import { useSlider } from '../../hooks/useSlider';
import clsx from 'clsx';
import styles from './Segmented.module.css';

export interface SegmentedOption<T extends string> {
  value: T;
  label: string;
}

export interface SegmentedProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  options: readonly SegmentedOption<T>[];
  /** Подпись группы для скринридера. */
  'aria-label': string;
  /** `pills`: отдельные кнопки с рамкой, ряд переносится на следующую строку (панели узкие); по умолчанию — капсула в одну строку. */
  variant?: 'capsule' | 'pills';
  /** `sm`: компактные кнопки (плотные панели, ряд оценок 1–10). */
  size?: 'md' | 'sm';
  /** Капсула на всю ширину: кнопки делят её поровну, на узком месте переносятся на следующий ряд. */
  block?: boolean;
  className?: string;
}

/** Сегментированный выбор «ровно один из». Radix сбрасывает значение повторным кликом, здесь это запрещено. */
export function Segmented<T extends string>({ value, onValueChange, options, variant = 'capsule', size = 'md', block = false, className, ...rest }: SegmentedProps<T>) {
  const ref = useRef<HTMLDivElement>(null);
  useSlider(ref, "[data-state='on']", value);
  return (
    <ToggleGroup.Root ref={ref}
      type="single"
      value={value}
      onValueChange={(next) => { if (next) onValueChange(next as T); }}
      className={clsx(styles.root, variant === 'pills' && styles.pills, size === 'sm' && styles.sm, block && styles.block, className)}
      aria-label={rest['aria-label']}
    >
      <span className={styles.indicator} aria-hidden="true" />
      {options.map((o) => (
        <ToggleGroup.Item key={o.value} value={o.value} data-rad className={styles.item}>
          {o.label}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
