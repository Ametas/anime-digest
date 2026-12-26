import { useTranslation } from '@anime-hub/i18n';
import { Button, ExternalLink } from '@anime-hub/ui';
import type { ComponentProps } from 'react';
import { type Media, wordsFor } from '../media';
import { VibixPlayer } from './VibixPlayer';
import { useWatchLinkOf } from './hooks';

interface Props {
  playback?: boolean;
  titleId: number;
  name: string;
  media?: Media;
  variant?: ComponentProps<typeof Button>['variant'];
  /** Класс обёртки-позиционера (положение на обложке); сама кнопка стилей снаружи не получает. */
  className?: string;
}

/** Для «Смотрю» приоритет у плеера. Личная ссылка всегда доступна в шторке. Ссылки приходят одним запросом на весь список. */
export function WatchButton({ playback, titleId, name, media = 'anime', variant = 'fill', className }: Props) {
  const { t } = useTranslation('site');
  const { link, player } = useWatchLinkOf(titleId).data ?? {};
  if (playback && player) return <span className={className}><VibixPlayer player={player} name={name} /></span>;
  if (!link) return null;
  const button = (
    <Button asChild variant={variant} size="sm">
      <ExternalLink href={link.url} aria-label={t('diary.link.watchOf', { name, host: link.host, context: wordsFor(media) })}>{t('diary.link.watchShort', { context: wordsFor(media) })}</ExternalLink>
    </Button>
  );
  // положение задаёт обёртка: собственные стили кнопки (position, порядок CSS в сборке) его не перебивают
  return className ? <span className={className}>{button}</span> : button;
}
