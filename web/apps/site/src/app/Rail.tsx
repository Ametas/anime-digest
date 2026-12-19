import { useTranslation } from '@anime-hub/i18n';
import { BrandMark, MoreIcon, useSlider } from '@anime-hub/ui';
import { useRef } from 'react';
import { Link, NavLink, useLocation } from 'react-router';
import { AdminLink } from '../features/access';
import { Festive, LogoDeco, useLookState } from '../features/look';
import { useEntitlements } from '../features/plan';
import { useParamSheet, useSettingsSheet } from '../features/settings';
import { MENU_KEY } from './MoreMenu';
import { isExtraPath, type NavItem, PRIMARY, useNavGroups } from './navItems';
import { preloadPage } from './pages';
import { preloadSettings } from './settingsContent';
import styles from './Rail.module.css';

/**
 * Капсула навигации: слева по центру на широком экране, снизу во всю ширину на узком. На узком в панели только главные разделы
 * (`PRIMARY`) и «Ещё» — меню с остальными (`MoreMenu`); все разделы в строку туда не помещались и вылезали за экран.
 * Страница тарифа — по логотипу (на узком — в меню «Ещё»).
 */
export function Rail() {
  const { t } = useTranslation('site');
  const { fest } = useLookState();
  const nav = useRef<HTMLElement>(null);
  // индикатор встаёт на первый показанный текущий пункт: на узком экране спрятанный раздел пропускается, и подсвечивается «Ещё»
  useSlider(nav, "[aria-current='page']:not([data-logo]), [data-current]", null);
  const groups = useNavGroups();
  const prepare = (path: NavItem['to']) => {
    if (path === '/settings') preloadSettings();
    else preloadPage(path);
  };
  const settings = useSettingsSheet();
  const menu = useParamSheet(MENU_KEY);
  const extraActive = isExtraPath(useLocation().pathname);
  const pro = (useEntitlements().data?.plan?.code ?? 'free') !== 'free';
  const cls = (item: NavItem) => (PRIMARY.has(item.key) ? styles.link : `${styles.link} ${styles.extra}`);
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
            {i === groups.length - 1 && <AdminLink className={`${styles.link} ${styles.extra}`} />}
            {group.map((item) => item.key === 'settings' ? (
              // настройки открываются шторкой поверх текущего экрана, а не переходом: не «текущий раздел»
              <Link key={item.key} to={{ search: settings.search }} aria-haspopup="dialog"
                onPointerEnter={() => prepare(item.to)} onFocus={() => prepare(item.to)}
                className={cls(item)} data-label={t(`nav.${item.key}`)} aria-label={t(`nav.${item.key}`)}>
                {item.icon}
              </Link>
            ) : (
              <NavLink key={item.key} to={item.to}
                onPointerEnter={() => prepare(item.to)}
                onFocus={() => prepare(item.to)}
                end={item.to === '/'} className={cls(item)} data-label={t(`nav.${item.key}`)} aria-label={t(`nav.${item.key}`)}>
                {item.icon}
              </NavLink>
            ))}
          </div>
        ))}
        <Link to={{ search: menu.search }} aria-haspopup="dialog" className={`${styles.link} ${styles.more}`}
          data-current={extraActive || undefined} aria-label={t('nav.more')}>
          <MoreIcon />
        </Link>
      </nav>
    </aside>
  );
}
