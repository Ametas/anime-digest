import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink } from '@anime-hub/ui';
import type { ComponentProps } from 'react';
import { useWatchLinkOf } from './hooks';

interface Props {
  titleId: number;
  name: string;
  variant?: ComponentProps<typeof Button>['variant'];
  /** Класс обёртки-позиционера (положение на обложке); сама кнопка стилей снаружи не получает. */
  className?: string;
}

/** «Смотреть» по ссылке записи («где смотрю»): открывает сайт в новой вкладке. Нет ссылки — ничего не рисуем. Ссылки приходят одним запросом на весь список. */
export function WatchButton({ titleId, name, variant = 'fill', className }: Props) {
  const { t } = useTranslation('site');
  const link = useWatchLinkOf(titleId).data;
  if (!link) return null;
  const button = (
    <Button asChild variant={variant} size="sm">
      <ExternalLink href={link.url} aria-label={t('diary.link.watchOf', { name, host: link.host })}>{t('diary.link.watchShort')}</ExternalLink>
    </Button>
  );
  // положение задаёт обёртка: собственные стили кнопки (position, порядок CSS в сборке) его не перебивают
  return className ? <span className={className}>{button}</span> : button;
}
