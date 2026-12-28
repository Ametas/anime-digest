import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { mediaOf, wordsFor } from '../media/model';
import { useAddToDiary } from './hooks';

interface Props {
  title: { id: number; name: string; manga?: object | null };
  /** Статус записи; пусто — тайтла в дневнике нет. */
  status?: components['schemas']['Status'] | null;
  /** Что обновить на своём экране, кроме дневника и поиска. */
  onAdded?: () => void;
  /** Узкая карточка: в метке только статус, без слов «в дневнике». */
  short?: boolean;
}

/** Тайтл каталога и дневник: метка «в дневнике: …» или кнопка «В дневник» (добавляет в планы). */
export function AddToDiary({ title, status, onAdded, short }: Props) {
  const { t } = useTranslation('site');
  const add = useAddToDiary();
  const context = wordsFor(mediaOf(title));
  // список мог и не перезапроситься (случайные тайтлы, советы): тогда статус берём из ответа на добавление
  const now = status ?? add.data?.entry.status;
  if (now) return <Badge tone="lav">{short ? t(`diary.status.${now}`, { context }) : t('schedule.inDiary', { status: t(`diary.status.${now}`, { context }).toLowerCase() })}</Badge>;
  return (
    <Button size="sm" loading={add.isPending} aria-label={t('schedule.addNamed', { name: title.name })} onClick={() => add.mutate({ kind: 'title', id: title.id }, { onSuccess: onAdded })}>
      {t('schedule.add')}
    </Button>
  );
}
