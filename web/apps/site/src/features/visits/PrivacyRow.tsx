import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow } from '@anime-hub/ui';
import { useNavigate } from 'react-router';
import { PRIVACY_PAGE } from './paths';

/** Строка настроек: что сайт знает о посещениях и где это выключить. */
export function PrivacyRow() {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  return (
    <SettingRow title={t('visits.privacy.title')} hint={t('visits.row.hint')}>
      <Button size="sm" onClick={() => void navigate(PRIVACY_PAGE)}>{t('visits.row.open')}</Button>
    </SettingRow>
  );
}
