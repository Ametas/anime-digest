import { useTranslation } from '@anime-hub/i18n';
import { Avatar, SettingGroup, SettingRow } from '@anime-hub/ui';
import type { ComponentType } from 'react';
import { LoginsSummary } from '../../features/login';
import { LookSummary } from '../../features/look';
import { NotifySummary } from '../../features/notifications';
import { useProfile } from '../../features/session';
import { DiarySummary, LocaleSummary, PlanSummary, type Section, SECTIONS, useSettingsPlace } from '../../features/settings';
import { SpeechSummary } from '../../features/speech';
import { ShortcutPanel } from '../../features/telegram';
import { SECTION_ICONS } from './sectionIcons';
import styles from './Settings.module.css';

const SUMMARIES: Record<Section, ComponentType> = {
  account: LoginsSummary, notify: NotifySummary, look: LookSummary, diary: DiarySummary, lang: LocaleSummary, privacy: SpeechSummary,
};

/** Первый экран настроек на телефоне: кто вошёл и шесть разделов, под названием каждого — что сейчас выбрано. */
export function SettingsHome() {
  const { t } = useTranslation('site');
  const { go } = useSettingsPlace();
  const me = useProfile().data;
  return (
    <>
      {me && (
        <SettingGroup>
          <SettingRow icon={<Avatar name={me.display_name ?? ''} seed={me.user_id} />} title={me.display_name} hint={<PlanSummary />} onOpen={() => go('account')} />
        </SettingGroup>
      )}
      <SettingGroup>
        {SECTIONS.map((s) => {
          const Summary = SUMMARIES[s];
          return <SettingRow key={s} icon={<span className={styles.icon}>{SECTION_ICONS[s]}</span>} title={t(`settings.places.${s}`)} hint={<Summary />} onOpen={() => go(s)} />;
        })}
      </SettingGroup>
      <ShortcutPanel />
    </>
  );
}
