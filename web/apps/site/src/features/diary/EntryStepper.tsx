import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { usePatchEntry } from './hooks';
import { type Entry, maxProgress } from './model';

/** Кнопки «−» и «+1 серия». Предел считает `model`, значение сохраняет API (абсолютным числом). Одни на карточку, строку и «Продолжить». */
export function EntryStepper({ entry, variant = 'fill', size = 'sm' }: { entry: Entry; variant?: 'fill' | 'outline'; size?: 'sm' | 'md' }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry();
  const name = entry.title.name;
  const set = (progress: number) => patch.mutate({ titleId: entry.title.id, body: { progress } });
  return (
    <>
      <Button radial variant={variant} size={size} aria-label={t('diary.episodes.minus', { name })} disabled={entry.progress <= 0 || patch.isPending} onClick={() => set(entry.progress - 1)}>−</Button>
      <Button radial variant={variant} size={size} aria-label={t('diary.episodes.plus', { name })} disabled={entry.progress >= maxProgress(entry) || patch.isPending} onClick={() => set(entry.progress + 1)}>
        {t('diary.episodes.addOne')}
      </Button>
    </>
  );
}
