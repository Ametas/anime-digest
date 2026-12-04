import { useTranslation } from '@anime-hub/i18n';
import { DiaryScreen } from '../../features/diary';

export function DiaryPage() {
  const { t } = useTranslation('site');
  return (
    <main>
      <h1>{t('nav.diary')}</h1>
      <DiaryScreen />
    </main>
  );
}
