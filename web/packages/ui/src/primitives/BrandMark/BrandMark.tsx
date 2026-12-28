import { Slot } from '@radix-ui/react-slot';
import clsx from 'clsx';
import type { HTMLAttributes } from 'react';
import styles from './BrandMark.module.css';

export interface BrandMarkProps extends HTMLAttributes<HTMLElement> {
  /** Платный тариф: золотое кольцо вокруг знака. */
  pro?: boolean;
  /** `lg` увеличивает знак вместе с украшениями (корона, колпак) без пересчёта их координат. */
  size?: 'md' | 'lg';
  /** Отдать оформление дочернему элементу (ссылка в панели навигации). */
  asChild?: boolean;
}

/** Знак сайта (буква) в круге: на наведении поворачивается с пружиной. Один на весь проект: панель навигации и страницы входа. */
export function BrandMark({ pro, size = 'md', asChild, className, children, ...rest }: BrandMarkProps) {
  const Comp = asChild ? Slot : 'span';
  return (
    <Comp className={clsx(styles.mark, size === 'lg' && styles.lg, pro && styles.pro, className)} {...rest}>
      {children}
    </Comp>
  );
}
