import { useTranslation } from '@anime-hub/i18n';
import { PlanIcon, Sheet } from '@anime-hub/ui';
import { Link, NavLink } from 'react-router';
import { AdminLink } from '../features/access';
import { useParamSheet, useSettingsSheet } from '../features/settings';
import { PRIMARY, useNavGroups } from './navItems';
import styles from './MoreMenu.module.css';

export const MENU_KEY = 'menu';

/**
 * Меню «Ещё» на узком экране: разделы, которые не поместились в нижнюю панель, строками с подписью, плюс тариф и (для админа) админка.
 * Открыто по `?menu=1`: «Назад» закрывает; переход в раздел уводит с параметра, и меню закрывается само. Настройки открываются вместо меню.
 */
export function MoreMenu() {
  const { t } = useTranslation('site');
  const menu = useParamSheet(MENU_KEY);
  const settings = useSettingsSheet([MENU_KEY]);
  const items = useNavGroups().flat().filter((item) => !PRIMARY.has(item.key));
  return (
    <Sheet open={menu.open} onOpenChange={(next) => { if (!next) menu.hide(); }} title={t('nav.more')} closeLabel={t('diary.sheet.close')} size="narrow">
      <nav className={styles.list} aria-label={t('nav.more')}>
        {items.map((item) => item.key === 'settings' ? (
          <Link key={item.key} to={{ search: settings.search }} replace className={styles.row}>{item.icon}<span>{t(`nav.${item.key}`)}</span></Link>
        ) : (
          <NavLink key={item.key} to={item.to} className={styles.row}>{item.icon}<span>{t(`nav.${item.key}`)}</span></NavLink>
        ))}
        <NavLink to="/pro" className={styles.row}><PlanIcon /><span>{t('nav.pro')}</span></NavLink>
        <AdminLink className={styles.row} labeled />
      </nav>
    </Sheet>
  );
}
