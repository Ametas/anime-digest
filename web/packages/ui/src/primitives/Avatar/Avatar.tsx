import clsx from 'clsx';
import styles from './Avatar.module.css';

const TONES = 5;

/** Первая буква имени для аватара-заглушки. */
export function initialOf(name: string): string {
  return Array.from(name.trim())[0]?.toUpperCase() ?? '?';
}

export interface AvatarProps {
  name: string;
  /** Число, от которого зависит цвет: у одного человека он всегда один и тот же. */
  seed: number;
  /** `xs`: рядом с именем в строке мелкого текста. */
  size?: 'md' | 'xs';
}

/** Кружок с первой буквой имени. Имя всегда написано рядом, поэтому скринридеру кружок не нужен. */
export function Avatar({ name, seed, size = 'md' }: AvatarProps) {
  return <span aria-hidden="true" className={clsx(styles.avatar, styles[`tone${Math.abs(seed) % TONES}`], size === 'xs' && styles.xs)}>{initialOf(name)}</span>;
}
