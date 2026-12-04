import { useTranslation } from '@anime-hub/i18n';
import { DiaryIcon, HomeIcon, ScheduleIcon, SearchIcon, SettingsIcon, StatsIcon } from '@anime-hub/ui';
import { NavLink } from 'react-router';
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
  return (
    <aside className={styles.rail}>
      <NavLink to="/pro" className={styles.logo} aria-label={t('nav.pro')} title={t('nav.pro')}>A</NavLink>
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
