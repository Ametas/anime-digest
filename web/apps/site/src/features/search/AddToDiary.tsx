import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { useAddToDiary } from './hooks';

interface Props {
  title: { id: number; name: string };
  /** Статус записи; пусто — тайтла в дневнике нет. */
  status?: components['schemas']['Status'] | null;
  /** Что обновить на своём экране, кроме дневника и поиска. */
  onAdded?: () => void;
}

/** Тайтл каталога и дневник: метка «в дневнике: …» или кнопка «В дневник» (добавляет в планы). */
export function AddToDiary({ title, status, onAdded }: Props) {
  const { t } = useTranslation('site');
  const add = useAddToDiary();
  // список мог и не перезапроситься (случайные тайтлы, советы): тогда статус берём из ответа на добавление
  const now = status ?? add.data?.entry.status;
  if (now) return <Badge tone="lav">{t('schedule.inDiary', { status: t(`diary.status.${now}`).toLowerCase() })}</Badge>;
  return (
    <Button size="sm" loading={add.isPending} aria-label={t('schedule.addNamed', { name: title.name })} onClick={() => add.mutate({ kind: 'title', id: title.id }, { onSuccess: onAdded })}>
      {t('schedule.add')}
    </Button>
  );
}
