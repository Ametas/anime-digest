import * as ToggleGroup from '@radix-ui/react-toggle-group';
import clsx from 'clsx';
import type { ReactNode } from 'react';
import { useGrouped } from '../SettingRow/grouped';
import styles from './ChoiceCards.module.css';

export interface ChoiceCard<T extends string> {
  value: T;
  /** Имя варианта для скринридера: содержимое может быть картинкой. Нет `content` — имя и есть содержимое. */
  label: string;
  content?: ReactNode;
  /** Пояснение под именем: вместо `content`, когда вариант — это название и пара слов. */
  hint?: string;
}

export interface ChoiceCardsProps<T extends string> {
  value: T;
  onValueChange: (value: T) => void;
  options: readonly ChoiceCard<T>[];
  'aria-label': string;
  /** `row`: тесный ряд маленьких карточек (шапка); `list`: столбец строк с отметкой слева (уровни, режимы), внутри `SettingGroup` — строки её карточки; `tiles`: плитки с картинкой и короткой подписью под ней; по умолчанию — сетка крупных. */
  layout?: 'grid' | 'row' | 'list' | 'tiles';
  disabled?: boolean;
  className?: string;
}

/** Выбор «ровно один из» карточками с любым содержимым (портрет, картинка, пара строк). Для коротких подписей есть `Segmented`. */
export function ChoiceCards<T extends string>({ value, onValueChange, options, layout = 'grid', disabled, className, ...rest }: ChoiceCardsProps<T>) {
  const grouped = useGrouped();
  return (
    <ToggleGroup.Root
      type="single"
      disabled={disabled}
      value={value}
      // повторный клик по выбранной карточке Radix считает снятием выбора: здесь выбор есть всегда
      onValueChange={(next) => { if (next) onValueChange(next as T); }}
      className={clsx(styles.root, styles[layout], grouped && styles.grouped, className)}
      aria-label={rest['aria-label']}
    >
      {options.map((o) => (
        <ToggleGroup.Item key={o.value} value={o.value} data-rad className={styles.card} aria-label={o.label}>{o.content ?? <><b>{o.label}</b>{o.hint && <span className={styles.hint}>{o.hint}</span>}</>}</ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}
