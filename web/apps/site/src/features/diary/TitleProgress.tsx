import { useTranslation } from '@anime-hub/i18n';
import { Progress } from '@anime-hub/ui';
import { mediaOf, wordsFor } from '../media';
import { type Entry, shareOf, totalOf } from './model';

/** Полоса «сколько пройдено» под обложкой. Сколько всего серий или глав, неизвестно — полосы нет. */
export function TitleProgress({ title, progress }: { title: Entry['title']; progress: number }) {
  const { t } = useTranslation('site');
  const total = totalOf(title);
  if (!total) return null;
  return <Progress value={shareOf(progress, total)} aria-label={t('diary.progressOf', { name: title.name, context: wordsFor(mediaOf(title)) })} />;
}
