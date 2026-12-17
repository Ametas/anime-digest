import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { usePatchEntry } from './hooks';
import { type Entry, maxProgress } from './model';

/**
 * Кнопки «−» и «+1 серия». Предел считает `model`, значение сохраняет API (абсолютным числом). Одни на карточку, строку, «Продолжить» и шторку.
 * `compact` — круглые кнопки «−» и «+» (панель записи в шторке), `middle` — что поставить между ними (там это счётчик «N / M»).
 */
export function EntryStepper({ saving, entry, variant = 'fill', size = 'sm', compact = false, middle }: { saving: boolean; entry: Entry; variant?: 'fill' | 'outline' | 'ghost'; size?: 'sm' | 'md'; compact?: boolean; middle?: ReactNode }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(entry.title.id);
  const name = entry.title.name;
  return (
    <>
      <Button radial variant={variant} size={compact ? 'iconSm' : size} aria-label={t('diary.episodes.minus', { name })} disabled={entry.progress <= 0 || saving} onClick={() => patch.step(entry, -1)}>−</Button>
      {middle}
      <Button radial variant={variant} size={compact ? 'iconSm' : size} aria-label={t('diary.episodes.plus', { name })} disabled={entry.progress >= maxProgress(entry) || saving} onClick={() => patch.step(entry, 1)}>
        {compact ? '+' : t('diary.episodes.addOne')}
      </Button>
    </>
  );
}
