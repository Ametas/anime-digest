import * as ToggleGroup from '@radix-ui/react-toggle-group';
import { type ReactNode, useState } from 'react';
import styles from './ThemePicker.module.css';

export interface ThemeOption<T extends string> {
  value: T;
  /** Название темы для скринридера и подсказки: кнопка без текста. */
  label: string;
  icon: ReactNode;
}

export interface ThemePickerProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  options: readonly ThemeOption<T>[];
  'aria-label': string;
}

/** Выбор темы значками: пилюля с круглым индикатором, который перетекает к выбранной кнопке; значок выбранной «проворачивается» (пружина). */
export function ThemePicker<T extends string>({ value, onValueChange, options, ...rest }: ThemePickerProps<T>) {
  const [spin, setSpin] = useState<T | null>(null);
  const index = Math.max(0, options.findIndex((o) => o.value === value));
  return (
    <ToggleGroup.Root
      type="single"
      value={value}
      onValueChange={(next) => { if (next) { setSpin(next as T); onValueChange(next as T); } }}
      className={styles.picker}
      aria-label={rest['aria-label']}
      style={{ '--n': options.length, '--i': index } as React.CSSProperties}
    >
      <span className={styles.indicator} aria-hidden="true" />
      {options.map((o) => (
        <ToggleGroup.Item key={o.value} value={o.value} className={spin === o.value ? `${styles.item} ${styles.spin}` : styles.item} aria-label={o.label} title={o.label} onAnimationEnd={() => setSpin(null)}>
          {o.icon}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
