import * as ToggleGroup from '@radix-ui/react-toggle-group';
import clsx from 'clsx';
import type { ReactNode } from 'react';
import styles from './ChoiceCards.module.css';

export interface ChoiceCard<T extends string> {
  value: T;
  /** Имя варианта для скринридера: содержимое может быть картинкой. */
  label: string;
  content: ReactNode;
}

export interface ChoiceCardsProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  options: readonly ChoiceCard<T>[];
  'aria-label': string;
  /** `row`: тесный ряд маленьких карточек (шапка); `list`: столбец строк с отметкой слева (уровни, режимы); по умолчанию — сетка крупных. */
  layout?: 'grid' | 'row' | 'list';
  disabled?: boolean;
  className?: string;
}

/** Выбор «ровно один из» карточками с любым содержимым (портрет, картинка, пара строк). Для коротких подписей есть `Segmented`. */
export function ChoiceCards<T extends string>({ value, onValueChange, options, layout = 'grid', disabled, className, ...rest }: ChoiceCardsProps<T>) {
  return (
    <ToggleGroup.Root
      type="single"
      disabled={disabled}
      value={value}
      // повторный клик по выбранной карточке Radix считает снятием выбора: здесь выбор есть всегда
      onValueChange={(next) => { if (next) onValueChange(next as T); }}
      className={clsx(styles.root, styles[layout], className)}
      aria-label={rest['aria-label']}
    >
      {options.map((o) => (
        <ToggleGroup.Item key={o.value} value={o.value} data-rad className={styles.card} aria-label={o.label}>{o.content}</ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
