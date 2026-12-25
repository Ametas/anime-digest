import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { mediaOf, wordsFor } from '../media';
import { type Counter, usePatchEntry } from './hooks';
import { type Entry, maxProgress, maxVolumes } from './model';

/**
 * Кнопки «−» и «+1 серия». Предел считает `model`, значение сохраняет API (абсолютным числом). Одни на карточку, строку, «Продолжить» и шторку.
 * `counter` — что считаем: серии (у манги главы) или тома. `compact` — круглые кнопки «−» и «+» (панель записи в шторке), `middle` — что поставить между ними (там это счётчик «N / M»).
 */
export function EntryStepper({ saving, entry, variant = 'fill', size = 'sm', compact = false, counter = 'progress', middle }: { saving: boolean; entry: Entry; variant?: 'fill' | 'outline' | 'ghost'; size?: 'sm' | 'md'; compact?: boolean; counter?: Counter; middle?: ReactNode }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(entry.title.id);
  const name = entry.title.name;
  const context = counter === 'progress_volumes' ? 'volumes' : wordsFor(mediaOf(entry.title));
  const value = entry[counter] ?? 0;
  const max = counter === 'progress' ? maxProgress(entry) : maxVolumes(entry);
  return (
    <>
      <Button radial variant={variant} size={compact ? 'iconSm' : size} aria-label={t('diary.episodes.minus', { name, context })} disabled={value <= 0 || saving} onClick={() => patch.step(entry, -1, counter)}>−</Button>
      {middle}
      <Button radial variant={variant} size={compact ? 'iconSm' : size} aria-label={t('diary.episodes.plus', { name, context })} disabled={value >= max || saving} onClick={() => patch.step(entry, 1, counter)}>
        {compact ? '+' : t('diary.episodes.addOne', { context })}
      </Button>
    </>
  );
}
