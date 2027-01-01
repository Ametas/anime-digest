import { useTranslation } from '@anime-hub/i18n';
import { SettingGroup } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { AccessPanel } from '../../features/access';
import { VisibilityRow } from '../../features/friends';
import { ImportGroup } from '../../features/import';
import { LoginsPanel } from '../../features/login';
import { LookSettings, MascotSettings } from '../../features/look';
import { LocalePanel, NotificationsPanel, SubscriptionsList } from '../../features/notifications';
import { ProfileBlocksRow } from '../../features/profile';
import { AccountPanel, DiarySettingsPanel, type Place, PlanPanel, useSettingsPlace } from '../../features/settings';
import { SpeechSettings } from '../../features/speech';
import { PrivacyPanel } from '../../features/visits';
import styles from './Settings.module.css';

/** Что стоит в каждом месте настроек. На широкой шторке подписки и маскот — части своих разделов, отдельных экранов у них нет. */
export function PlaceContent({ place }: { place: Exclude<Place, 'root'> }) {
  const { t } = useTranslation('site');
  const { wide, go } = useSettingsPlace();
  const content: Record<typeof place, () => ReactNode> = {
    account: () => <><PlanPanel /><LoginsPanel /><AccessPanel /><AccountPanel /></>,
    notify: () => <NotificationsPanel onSubs={wide ? undefined : () => go('subs')} onZone={() => go('lang')} />,
    subs: () => <SubscriptionsList />,
    look: () => <LookSettings onMascot={wide ? undefined : () => go('mascot')} />,
    mascot: () => <MascotSettings />,
    diary: () => <><DiarySettingsPanel /><ImportGroup /></>,
    lang: () => <LocalePanel />,
    privacy: () => <><SpeechSettings /><SettingGroup title={t('settings.friends.title')}><VisibilityRow /><ProfileBlocksRow /></SettingGroup><PrivacyPanel /></>,
  };
  return (
    <div className={styles.content}>
      {wide && <h2 className={styles.title}>{t(`settings.places.${place}`)}</h2>}
      {content[place]()}
    </div>
  );
}
