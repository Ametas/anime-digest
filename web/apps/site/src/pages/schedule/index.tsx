import { useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { ScheduleScreen, useToday } from '../../features/schedule';

export function SchedulePage() {
  const { t } = useTranslation('site');
  const now = useToday();
  return (
    <main>
      <PageHeader title={t('nav.schedule')} caption={now ? t('schedule.caption', { zone: now.timeZone }) : undefined} />
      <ScheduleScreen />
    </main>
  );
}
