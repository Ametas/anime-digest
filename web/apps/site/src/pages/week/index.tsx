import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { OpenScheduleScreen } from '../../features/schedule';
import { useDocumentTitle } from '../../features/title';

/** Открытое расписание недели: тот же календарь, что у вошедших. */
export function WeekPage() {
  const { t } = useTranslation('site');
  const title = t('nav.schedule');
  useDocumentTitle(title, title, t('title'));
  return (
    <main>
      <PageHeader title={title} caption={t('schedule.openCaption')} />
      <OpenScheduleScreen />
    </main>
  );
}
