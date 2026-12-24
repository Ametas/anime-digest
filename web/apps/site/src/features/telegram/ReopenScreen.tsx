import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';
import { closeInTelegram } from './launch';

/** Войти по данным запуска не вышло (устарели или уже использованы): свежие Telegram выдаёт только при новом открытии. */
export function ReopenScreen() {
  const { t } = useTranslation('site');
  return (
    <EmptyState title={t('telegram.reopen.title')} role="alert" action={<Button variant="fill" onClick={closeInTelegram}>{t('telegram.reopen.close')}</Button>}>
      <p>{t('telegram.reopen.hint')}</p>
    </EmptyState>
  );
}
