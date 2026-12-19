import { useTranslation } from '@anime-hub/i18n';
import { ExternalLink } from '@anime-hub/ui';
import type { PendingConfirmation } from './confirm';

/** Ожидание «Подтвердить» в боте хаба: что сделать и ссылка на бота с кодом (если бот не смог написать первым или сообщение потерялось). */
export function ConfirmWait({ pending }: { pending: PendingConfirmation }) {
  const { t } = useTranslation('site');
  return (
    <span role="status">
      {' '}{t('settings.admin.confirm.wait')}
      {pending.botUrl && (
        <>
          {' '}<ExternalLink href={pending.botUrl}>{t('settings.admin.confirm.openBot')}</ExternalLink>
        </>
      )}
    </span>
  );
}
