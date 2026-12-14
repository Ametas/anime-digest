import { useTranslation } from '@anime-hub/i18n';
import { BrandMark, DiaryIcon, FriendsIcon, HomeIcon, ProfileIcon, ScheduleIcon, SearchIcon, SettingsIcon, SparkIcon, StatsIcon } from '@anime-hub/ui';
import { useSlider } from '@anime-hub/ui';
import { useRef } from 'react';
import { Link, NavLink } from 'react-router';
import { AdminLink } from '../features/access';
import { Festive, LogoDeco, useLookState } from '../features/look';
import { useIdentifyStatus } from '../features/identify';
import { useEntitlements } from '../features/plan';
import { useSettingsSheet } from '../features/settings';
import { preloadPage } from './pages';
import { preloadSettings } from './settingsContent';
import styles from './Rail.module.css';

/** Разделы сайта: порядок и группы как в демо (главная · дневник, расписание, поиск, статистика · настройки). */
const GROUPS = [
  [{ to: '/', key: 'home', icon: <HomeIcon /> }],
  [
    { to: '/diary', key: 'diary', icon: <DiaryIcon /> },
    { to: '/schedule', key: 'schedule', icon: <ScheduleIcon /> },
    { to: '/search', key: 'search', icon: <SearchIcon /> },
    { to: '/identify', key: 'identify', icon: <SparkIcon /> },
    { to: '/recommendations', key: 'recommendations', icon: <SparkIcon /> },
    { to: '/stats', key: 'stats', icon: <StatsIcon /> },
    { to: '/friends', key: 'friends', icon: <FriendsIcon /> },
    { to: '/profile', key: 'profile', icon: <ProfileIcon /> },
  ],
  [{ to: '/settings', key: 'settings', icon: <SettingsIcon /> }],
] as const;

/** Капсула навигации: слева по центру на широком экране, снизу на узком. Страница тарифа — по логотипу. */
export function Rail() {
  const { t } = useTranslation('site');
  const { fest } = useLookState();
  const nav = useRef<HTMLElement>(null);
  useSlider(nav, "[aria-current='page']:not([data-logo])", null);
  // «Рекомендации» заморожены (решение владельца 13.12.2026, `docs/recommendations-state.md`): пункта в меню нет, экран по прямой ссылке остаётся за флагом API
  // «Что за аниме» появляется в меню, только когда функция включена (API отвечает 404, пока она выключена)
  const hasIdentify = useIdentifyStatus().isSuccess;
  const groups = GROUPS.map((g) => g.filter((item) => item.key !== 'recommendations' && (item.key !== 'identify' || hasIdentify)));
  const prepare = (path: (typeof GROUPS)[number][number]['to']) => {
    if (path === '/settings') preloadSettings();
    else if (path !== '/recommendations') preloadPage(path);
  };
  const settings = useSettingsSheet();
  const pro = (useEntitlements().data?.plan?.code ?? 'free') !== 'free';
  return (
    <aside className={fest ? `${styles.rail} ${styles.fest}` : styles.rail}>
      <BrandMark asChild pro={pro}>
        <NavLink to="/pro" data-logo className={styles.logo} aria-label={t('nav.pro')} title={t('nav.pro')}>
          A
          <Festive>{(pro || fest) && <LogoDeco pro={pro} fest={fest} />}</Festive>
        </NavLink>
      </BrandMark>
      <nav ref={nav} className={styles.nav} aria-label={t('nav.label')}>
        <span className={styles.indicator} aria-hidden="true" />
        {groups.map((group, i) => (
          <div key={i} className={styles.group}>
            {i > 0 && <span className={styles.sep} role="separator" aria-hidden="true" />}
            {i === groups.length - 1 && <AdminLink className={styles.link} />}
            {group.map((item) => item.key === 'settings' ? (
              // настройки открываются шторкой поверх текущего экрана, а не переходом: не «текущий раздел»
              <Link key={item.key} to={{ search: settings.search }} aria-haspopup="dialog"
                onPointerEnter={() => prepare(item.to)} onFocus={() => prepare(item.to)}
                className={styles.link} data-label={t(`nav.${item.key}`)} aria-label={t(`nav.${item.key}`)}>
                {item.icon}
              </Link>
            ) : (
              <NavLink key={item.key} to={item.to}
                onPointerEnter={() => prepare(item.to)}
                onFocus={() => prepare(item.to)}
                end={item.to === '/'} className={styles.link} data-label={t(`nav.${item.key}`)} aria-label={t(`nav.${item.key}`)}>
                {item.icon}
              </NavLink>
            ))}
          </div>
        ))}
      </nav>
    </aside>
  );
}
