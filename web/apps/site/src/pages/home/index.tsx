import { useTranslation } from '@anime-hub/i18n';
import { PageHeader, Placeholder, Section } from '@anime-hub/ui';
import { Festive, FestStrip, useLookState } from '../../features/look';
import styles from './home.module.css';

/**
 * Главная в раскладке демо: слева закреплённые дайджесты и лента паблика, справа популярное, «Для вас» и случайное.
 * Данных для этих блоков пока нет (дайджесты и ленту не собираем, популярное и подборки не заведены задачей),
 * поэтому каждый блок — заглушка «Скоро»; места под настоящее содержимое уже на своих местах.
 */
export function HomePage() {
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
            <Placeholder title={t('home.digests.morning')} label={soon}>{t('home.digests.hint')}</Placeholder>
            <Placeholder title={t('home.digests.evening')} label={soon}>{t('home.digests.hint')}</Placeholder>
          </div>
        </section>
        <Section className={styles.feed} title={t('home.news.title')} aside={t('home.news.aside')}>
          <Placeholder label={soon}>{t('home.news.hint')}</Placeholder>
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
