import { useTranslation } from '@anime-hub/i18n';
import { SettingGroup, SettingRow } from '@anime-hub/ui';
import { useNavigate } from 'react-router';
import { useImportSheet } from './useImportSheet';

/** «Перенести список» в настройках: открывает шторку импорта вместо них. */
export function ImportGroup() {
  const { t } = useTranslation('site');
  const navigate = useNavigate();
  const { search } = useImportSheet();
  return (
    <SettingGroup title={t('import.group')}>
      <SettingRow title={t('import.title')} hint={t('import.hint')} onOpen={() => void navigate({ search })} />
    </SettingGroup>
  );
}
