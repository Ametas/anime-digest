import { useTranslation } from '@anime-hub/i18n';
import { PageHeader, Section } from '@anime-hub/ui';
import { lazy, Suspense } from 'react';
import { ChannelFeed, MorningDigest } from '../../features/channel';
import { ForYouBlock, PopularBlock, RandomBlock } from '../../features/discover';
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
 * Главная в раскладке демо: слева дайджест, «Ваш вечер» и лента паблика, справа популярное, «Для вас» и случайное.
 */
function UserHome() {
  const { t, i18n } = useTranslation('site');
  // паблик ведётся по-русски: человеку с другим языком его выпуски и ленту не показываем
  const channel = i18n.language === 'ru';
  const { fest } = useLookState();
  return (
    <main>
      <PageHeader title={t('nav.home')} caption={t('home.caption')} />
      <Festive>{fest && <FestStrip />}</Festive>
      <div className={styles.home}>
        <section className={styles.pin} aria-label={t('home.digests.title')}>
          <div className={styles.digs}>
            {channel && <MorningDigest />}
            <EveningCard />
          </div>
        </section>
        {channel && (
          <Section className={styles.feed} title={t('home.news.title')}>
            <ChannelFeed />
          </Section>
        )}
        <aside className={styles.side}>
          <PopularBlock />
          <ForYouBlock />
          <RandomBlock />
        </aside>
      </div>
    </main>
  );
}
