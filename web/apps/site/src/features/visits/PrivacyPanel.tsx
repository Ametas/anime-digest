import { useTranslation } from '@anime-hub/i18n';
import { SettingGroup, SettingRow } from '@anime-hub/ui';
import { useNavigate } from 'react-router';
import { CountingRow } from './CountingRow';
import { PRIVACY_PAGE } from './paths';

/** Данные о посещениях: выключить учёт и прочитать, что сайт хранит. */
export function PrivacyPanel() {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  return (
    <SettingGroup title={t('settings.data.title')}>
      <CountingRow />
      <SettingRow title={t('settings.data.more')} onOpen={() => void navigate(PRIVACY_PAGE)} />
    </SettingGroup>
  );
}
