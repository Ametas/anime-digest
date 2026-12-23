import { useTranslation } from '@anime-hub/i18n';
import { PageHeader, Placeholder, Section } from '@anime-hub/ui';
import { lazy, Suspense } from 'react';
import { ChannelFeed, MorningDigest } from '../../features/channel';
import { EveningCard } from '../../features/evening';
import { Festive, FestStrip, useLookState } from '../../features/look';
import { useViewer } from '../../features/session';
import styles from './home.module.css';

/** Гостевая главная — отдельный кусок: вошедшему пользователю её код не приходит. */
const GuestHome = lazy(() => import('../../features/landing').then((m) => ({ default: m.GuestHome })));

/** `/`: гостю — лендинг, вошедшему — главная. */
export function HomePage() {
  const viewer = useViewer();
  if (viewer === 'guest') {
    return (
      <Suspense fallback={null}>
        <GuestHome />
      </Suspense>
    );
  }
  return <UserHome />;
}

/**
 * Главная в раскладке демо: слева дайджесты и лента паблика, справа популярное, «Для вас» и случайное.
 * Дайджест и лента берутся из канала, «Ваш вечер» — из дневника и расписания человека; у остальных блоков данных пока нет (не заведены задачей), поэтому там заглушки «Скоро».
 */
function UserHome() {
  const { t } = useTranslation('site');
  const soon = t('home.soon');
  const { fest } = useLookState();
  return (
    <main>
      <PageHeader title={t('nav.home')} caption={t('home.caption')} />
      <Festive>{fest && <FestStrip />}</Festive>
      <div className={styles.home}>
        <section className={styles.pin} aria-label={t('home.digests.title')}>
          <div className={styles.digs}>
            <MorningDigest />
            <EveningCard />
          </div>
        </section>
        <Section className={styles.feed} title={t('home.news.title')}>
          <ChannelFeed />
        </Section>
        <aside className={styles.side}>
          <Section title={t('home.popular.title')}>
            <Placeholder label={soon}>{t('home.popular.hint')}</Placeholder>
          </Section>
          <Section title={t('home.forYou.title')}>
            <Placeholder title={t('home.forYou.card')} label={soon}>{t('home.forYou.hint')}</Placeholder>
          </Section>
          <Section title={t('home.random.title')}>
            <Placeholder label={soon}>{t('home.random.hint')}</Placeholder>
          </Section>
        </aside>
      </div>
    </main>
  );
}
