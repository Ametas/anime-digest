import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { usePatchEntry } from './hooks';
import { type Entry, maxProgress } from './model';

/** Кнопки «−» и «+1 серия». Предел считает `model`, значение сохраняет API (абсолютным числом). Одни на карточку, строку и «Продолжить». */
export function EntryStepper({ saving, entry, variant = 'fill', size = 'sm' }: { saving: boolean; entry: Entry; variant?: 'fill' | 'outline'; size?: 'sm' | 'md' }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(entry.title.id);
  const name = entry.title.name;
  return (
    <>
      <Button radial variant={variant} size={size} aria-label={t('diary.episodes.minus', { name })} disabled={entry.progress <= 0 || saving} onClick={() => patch.step(entry, -1)}>−</Button>
      <Button radial variant={variant} size={size} aria-label={t('diary.episodes.plus', { name })} disabled={entry.progress >= maxProgress(entry) || saving} onClick={() => patch.step(entry, 1)}>
        {t('diary.episodes.addOne')}
      </Button>
    </>
  );
}
