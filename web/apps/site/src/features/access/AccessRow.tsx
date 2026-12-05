import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow } from '@anime-hub/ui';
import { useAccessStatus, useOpenAdmin } from './useAccess';

/**
 * Строка «Админка» в настройках: видна только администратору чата модерации (остальным сервер отвечает 404, строки нет).
 * Код админки сюда не входит: он загружается с сервера только после того, как открыта админская сессия.
 */
export function AccessRow() {
  const { t } = useTranslation('site');
  const status = useAccessStatus();
  const { open, busy, failure } = useOpenAdmin();
  const data = status.data;
  if (!data) return null;
  const kind = data.elevated ? 'open' : data.passkeys > 0 ? 'passkey' : 'confirm';
  return (
    <SettingRow
      title={t('settings.admin.title')}
      hint={
        <>
          {t(`settings.admin.hint.${kind}`)}
          {failure && <span role="alert"> {t(`settings.admin.error.${failure}`)}</span>}
        </>
      }
    >
      <Button variant="fill" size="sm" loading={busy} onClick={() => open(data)}>
        {t(`settings.admin.button.${kind}`)}
      </Button>
    </SettingRow>
  );
}
