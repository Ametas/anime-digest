import { useTranslation } from '@anime-hub/i18n';
import { Button, SettingRow } from '@anime-hub/ui';
import { ConfirmWait } from './ConfirmWait';
import { useAccessStatus, useOpenAdmin } from './useAccess';

/**
 * Строка «Админка» в настройках: видна только администратору чата модерации (остальным сервер отвечает 404, строки нет).
 * Открыть админку можно двумя равноправными способами: подтверждением входа на сайт (и «Подтвердить» в боте хаба) или passkey (если ключ добавлен).
 * Код админки сюда не входит: он загружается с сервера только после того, как открыта админская сессия.
 */
export function AccessRow() {
  const { t } = useTranslation('site');
  const status = useAccessStatus();
  const { open, busy, failure, waiting } = useOpenAdmin();
  const data = status.data;
  if (!data) return null;
  const hasKey = data.passkeys > 0;
  const kind = data.elevated ? 'open' : hasKey ? 'both' : 'confirm';
  return (
    <SettingRow
      title={t('settings.admin.title')}
      hint={
        <>
          {t(`settings.admin.hint.${kind}`)}
          {waiting && <ConfirmWait pending={waiting} />}
          {failure && <span role="alert"> {t(`settings.admin.error.${failure}`)}</span>}
        </>
      }
    >
      <Button variant="fill" size="sm" loading={busy} onClick={() => open(data, 'confirm')}>
        {t(data.elevated ? 'settings.admin.button.open' : 'settings.admin.button.confirm')}
      </Button>
      {hasKey && !data.elevated && (
        <Button size="sm" loading={busy} onClick={() => open(data, 'passkey')}>
          {t('settings.admin.button.passkey')}
        </Button>
      )}
    </SettingRow>
  );
}
