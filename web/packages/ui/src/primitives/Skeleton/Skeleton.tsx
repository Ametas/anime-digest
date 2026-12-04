import type { CSSProperties, HTMLAttributes } from 'react';
import styles from './Skeleton.module.css';

export interface SkeletonProps extends HTMLAttributes<HTMLSpanElement> {
  /** Ширина и высота блока (любая CSS-длина). */
  width?: string;
  height?: string;
  /** Форма: прямоугольник по умолчанию, `cover` — пропорция обложки 2:3. */
  shape?: 'line' | 'cover';
}

/** Заглушка на месте будущего содержимого: серый блок с бегущим бликом. Скринридеру не виден (`aria-hidden`): о загрузке сообщает сам экран. */
export function Skeleton({ width = '100%', height = '14px', shape = 'line', className, style, ...rest }: SkeletonProps) {
  const css = { '--sk-w': width, '--sk-h': height, ...style } as CSSProperties;
  return <span aria-hidden="true" className={[styles.skeleton, shape === 'cover' && styles.cover, className].filter(Boolean).join(' ')} style={css} {...rest} />;
}
