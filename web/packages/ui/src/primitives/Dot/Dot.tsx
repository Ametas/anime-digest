import clsx from 'clsx';
import styles from './Dot.module.css';

export interface DotProps {
  tone?: 'ok' | 'warn' | 'bad' | 'off' | 'accent';
  /** Прямо сейчас что-то происходит: от точки расходятся круги. */
  live?: boolean;
}

/** Точка состояния перед подписью. Украшение: смысл несёт текст рядом. */
export function Dot({ tone = 'off', live }: DotProps) {
  return <span className={clsx(styles.dot, styles[tone])} aria-hidden="true">{live && <i data-ambient="" className={styles.wave} />}</span>;
}
