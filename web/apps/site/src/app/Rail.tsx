import { useTranslation } from '@anime-hub/i18n';
import { DiaryIcon, HomeIcon, ScheduleIcon, SearchIcon, SettingsIcon, StatsIcon } from '@anime-hub/ui';
import { NavLink } from 'react-router';
import { LogoDeco, useLookState } from '../features/look';
import { useEntitlements } from '../features/plan';
import styles from './Rail.module.css';

/** Разделы сайта: порядок и группы как в демо (главная · дневник, расписание, поиск, статистика · настройки). */
const GROUPS = [
  [{ to: '/', key: 'home', icon: <HomeIcon /> }],
  [
    { to: '/diary', key: 'diary', icon: <DiaryIcon /> },
    { to: '/schedule', key: 'schedule', icon: <ScheduleIcon /> },
    { to: '/search', key: 'search', icon: <SearchIcon /> },
    { to: '/stats', key: 'stats', icon: <StatsIcon /> },
  ],
  [{ to: '/settings', key: 'settings', icon: <SettingsIcon /> }],
] as const;

/** Капсула навигации: слева по центру на широком экране, снизу на узком. Страница тарифа — по логотипу. */
export function Rail() {
  const { t } = useTranslation('site');
  const { fest } = useLookState();
  const pro = (useEntitlements().data?.plan?.code ?? 'free') !== 'free';
  return (
    <aside className={fest ? `${styles.rail} ${styles.fest}` : styles.rail}>
      <NavLink to="/pro" className={pro ? `${styles.logo} ${styles.pro}` : styles.logo} aria-label={t('nav.pro')} title={t('nav.pro')}>
        A
        <LogoDeco pro={pro} fest={fest} />
      </NavLink>
      <nav className={styles.nav} aria-label={t('nav.label')}>
        {GROUPS.map((group, i) => (
          <div key={i} className={styles.group}>
            {i > 0 && <span className={styles.sep} role="separator" aria-hidden="true" />}
            {group.map((item) => (
              <NavLink key={item.key} to={item.to} end={item.to === '/'} className={styles.link} data-label={t(`nav.${item.key}`)} aria-label={t(`nav.${item.key}`)}>
                {item.icon}
              </NavLink>
            ))}
          </div>
        ))}
      </nav>
    </aside>
  );
}
