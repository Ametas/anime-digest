import { useTranslation } from '@anime-hub/i18n';
import { Placeholder } from '@anime-hub/ui';
import { ContinueSlab } from '../../features/diary';
import { TodaySlab } from '../../features/schedule';
import styles from './home.module.css';

/** Главная: «Продолжить» и «Сегодня выходит» из API, дайджесты и лента паблика — заглушки (их пока не собираем). */
export function HomePage() {
  const { t } = useTranslation('site');
  return (
    <main className={styles.page}>
      <h1>{t('nav.home')}</h1>
      <ContinueSlab />
      <TodaySlab />
      <div className={styles.stubs}>
        <Placeholder title={t('home.digests.title')} label={t('home.soon')}>{t('home.digests.hint')}</Placeholder>
        <Placeholder title={t('home.news.title')} label={t('home.soon')}>{t('home.news.hint')}</Placeholder>
      </div>
    </main>
  );
}
