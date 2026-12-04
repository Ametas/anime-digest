import { useFormat, useTranslation } from '@anime-hub/i18n';
import { PageHeader } from '@anime-hub/ui';
import { DiaryScreen } from '../../features/diary';

export function DiaryPage() {
  const { t } = useTranslation('site');
  const { weekdayDate } = useFormat();
  return (
    <main>
      <PageHeader title={t('nav.diary')} caption={weekdayDate(new Date())} />
      <DiaryScreen />
    </main>
  );
}
