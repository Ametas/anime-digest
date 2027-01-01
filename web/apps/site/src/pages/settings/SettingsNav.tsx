import { useTranslation } from '@anime-hub/i18n';
import { Avatar } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useProfile } from '../../features/session';
import { PlanSummary, SECTIONS, useSettingsPlace } from '../../features/settings';
import { SECTION_ICONS } from './sectionIcons';
import styles from './Settings.module.css';

/** Список разделов слева на широкой шторке: кто вошёл и куда можно перейти. Разделы сменяют друг друга в одной записи истории. */
export function SettingsNav() {
  const { t } = useTranslation('site');
  const { place, searchOf } = useSettingsPlace();
  const me = useProfile().data;
  return (
    <nav className={styles.nav} aria-label={t('settings.nav')}>
      {me && (
        <div className={styles.me}>
          <Avatar name={me.display_name ?? ''} seed={me.user_id} />
          <p><b>{me.display_name}</b><span><PlanSummary /></span></p>
        </div>
      )}
      {SECTIONS.map((s) => (
        <Link key={s} replace to={{ search: searchOf(s) }} className={styles.link} aria-current={s === place ? 'page' : undefined}>
          {SECTION_ICONS[s]}{t(`settings.places.${s}`)}
        </Link>
      ))}
    </nav>
  );
}
