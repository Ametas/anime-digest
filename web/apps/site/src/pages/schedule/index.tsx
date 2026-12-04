import { useTranslation } from '@anime-hub/i18n';
import { ScheduleScreen } from '../../features/schedule';

export function SchedulePage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('nav.schedule')}</h1>
      <ScheduleScreen />
    </main>
  );
}
