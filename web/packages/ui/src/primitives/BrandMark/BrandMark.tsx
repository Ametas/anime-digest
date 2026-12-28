import { Slot, Slottable } from '@radix-ui/react-slot';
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

/**
 * Логотип: четырёхлучевая звезда в круге, на наведении поворачивается с пружиной. Один на весь проект: панель навигации, гостевые страницы, вход.
 * Та же звезда — на обложках канала (`libs/go/digestcover`, `star`) и в значке вкладки (`apps/site/public/favicon.svg`). Дети — украшения поверх.
 */
export function BrandMark({ pro, size = 'md', asChild, className, children, ...rest }: BrandMarkProps) {
  const Comp = asChild ? Slot : 'span';
  return (
    <Comp className={clsx(styles.mark, size === 'lg' && styles.lg, pro && styles.pro, className)} {...rest}>
      <svg className={styles.star} viewBox="0 0 24 24" aria-hidden="true"><path d="M12 0Q12 12 24 12 12 12 12 24 12 12 0 12 12 12 12 0Z" /></svg>
      <Slottable>{children}</Slottable>
    </Comp>
  );
}
