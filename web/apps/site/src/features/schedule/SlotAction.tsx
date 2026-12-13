import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button } from '@anime-hub/ui';
import { usePatchEntry } from '../diary';
import { useAddToDiary } from '../search';
import { useRefreshSchedule } from './hooks';
import { canMark, episodeLabel, type ScheduleItem } from './model';

/** Действие над строкой расписания: «Отметить серию N» у «Смотрю», метка статуса у остальных записей, «В дневник» у тайтла вне дневника. */
export function SlotAction({ item }: { item: ScheduleItem }) {
  const { t } = useTranslation('site');
  const patch = usePatchEntry(item.title.id);
  const add = useAddToDiary();
  const refresh = useRefreshSchedule();
  const name = item.title.name;
  if (item.status === 'watching') {
    const episode = episodeLabel(Math.floor(item.episode));
    return (
      <Button variant="fill" size="sm" disabled={!canMark(item) || patch.isPending} aria-label={t('schedule.markNamed', { name, episode })}
        onClick={() => patch.mutate({ titleId: item.title.id, body: { progress: Math.floor(item.episode) } }, { onSuccess: refresh })}>
        {t('schedule.mark', { episode })}
      </Button>
    );
  }
  if (item.status) return <Badge tone="lav">{t('schedule.inDiary', { status: t(`diary.status.${item.status}`).toLowerCase() })}</Badge>;
  return (
    <Button size="sm" loading={add.isPending} aria-label={t('schedule.addNamed', { name })} onClick={() => add.mutate({ kind: 'title', id: item.title.id }, { onSuccess: refresh })}>
      {t('schedule.add')}
    </Button>
  );
}
