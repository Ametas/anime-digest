import { OverlayButton, useRise } from '@anime-hub/ui';
import type { ComponentProps, ReactNode } from 'react';
import cards from './cards.module.css';
import { sheetIntent } from './loadContent';
import { TitleCover } from './TitleCover';
import { useOpenTitle } from './useOpenTitle';

interface Props {
  title: ComponentProps<typeof TitleCover>['title'];
  className?: string;
  /** Без типа и года на обложке. */
  compact?: boolean;
  /** Под названием: пояснение и кнопка (она лежит выше растянутой). */
  children?: ReactNode;
}

/** Плитка тайтла для слайдера: обложка и название; нажатие на плитку открывает тайтл в шторке. */
export function TitleTile({ title, className, compact, children }: Props) {
  const rise = useRise();
  const { openTitle } = useOpenTitle();
  return (
    <li {...rise} className={className ? `${cards.card} ${className}` : cards.card}>
      <div data-zoom className={cards.cover}><TitleCover title={title} bare compact={compact} /></div>
      <p className={cards.name} title={title.name}>{title.name}</p>
      <OverlayButton aria-label={title.name} {...sheetIntent} onClick={() => openTitle(title.id)} />
      {children}
    </li>
  );
}
