import { useTranslation } from '@anime-hub/i18n';
import { Placeholder } from '@anime-hub/ui';

/** База данных и система: размеры таблиц, очереди, версия и аптайм сервисов API пока не отдаёт. */
export function SystemPage() {
  const { t } = useTranslation('admin');
  return (
    <>
      <Placeholder title={t('system.db.title')} label={t('common.soon')}>{t('system.db.hint')}</Placeholder>
      <Placeholder title={t('system.services.title')} label={t('common.soon')}>{t('system.services.hint')}</Placeholder>
    </>
  );
}
