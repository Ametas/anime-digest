import { useTranslation } from '@anime-hub/i18n';
import { PlanIcon, Sheet } from '@anime-hub/ui';
import { Link, NavLink } from 'react-router';
import { AdminLink } from '../features/access';
import { useGestureHint } from '../features/gestures';
import { useParamSheet, useSettingsSheet } from '../features/settings';
import { PRIMARY, useNavGroups } from './navItems';
import styles from './MoreMenu.module.css';

export const MENU_KEY = 'menu';

/**
 * Меню «Ещё» на узком экране: нижняя панель вырастает вверх. Главные разделы остаются под пальцем на своих местах, над ними — остальные с подписями,
 * тариф и (для админа) админка. Открыто по `?menu=1`: «Назад» закрывает; переход заменяет эту запись истории, поэтому «Назад» из раздела меню
 * не открывает. Настройки открываются вместо меню.
 */
export function MoreMenu() {
  const { t } = useTranslation('site');
  const menu = useParamSheet(MENU_KEY);
  const settings = useSettingsSheet([MENU_KEY]);
  const hint = useGestureHint('dock', menu.open);
  const all = useNavGroups().flat();
  const main = all.filter((item) => PRIMARY.has(item.key));
  return (
    <Sheet
      open={menu.open} onOpenChange={(next) => { if (!next) menu.hide(); }} title={t('nav.more')} closeLabel={t('diary.sheet.close')} variant="dock"
      hint={hint.shown ? t('nav.hint') : undefined} onSwipe={hint.learned}
      footer={main.map((item) => (
        <NavLink key={item.key} to={item.to} end={item.to === '/'} replace className={styles.main} aria-label={t(`nav.${item.key}`)}>{item.icon}</NavLink>
      ))}
    >
      <nav className={styles.grid} aria-label={t('nav.more')}>
        {all.filter((item) => !PRIMARY.has(item.key)).map((item) => item.key === 'settings' ? (
          <Link key={item.key} to={{ search: settings.search }} replace className={styles.tile}>{item.icon}<span>{t(`nav.${item.key}`)}</span></Link>
        ) : (
          <NavLink key={item.key} to={item.to} replace className={styles.tile}>{item.icon}<span>{t(`nav.${item.key}`)}</span></NavLink>
        ))}
        <NavLink to="/pro" replace className={styles.tile}><PlanIcon /><span>{t('nav.pro')}</span></NavLink>
        <AdminLink className={styles.tile} labeled />
      </nav>
    </Sheet>
  );
}
