import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow } from '@anime-hub/ui';
import { Link } from 'react-router';
import { useImportSheet } from './useImportSheet';

/** Строка настроек «Перенести список» — открывает шторку импорта. */
export function ImportRow() {
  const { t } = useTranslation('site');
  const { search } = useImportSheet();
  return (
    <SettingRow title={t('import.title')} hint={t('import.hint')}>
      <Button asChild size="sm"><Link to={{ search }}>{t('import.openRow')}</Link></Button>
    </SettingRow>
  );
}
