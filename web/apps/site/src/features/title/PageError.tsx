import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState } from '@anime-hub/ui';

interface PageErrorProps {
  error: unknown;
  /** Слова для случая, когда такой страницы действительно нет. */
  missing: { title: string; hint: string };
  onRetry: () => void;
}

/** Открытая страница не загрузилась. «Такой страницы нет» говорим, только если это ответил сервер: перегрузка и обрыв проходят, и страницу можно открыть снова. */
export function PageError({ error, missing, onRetry }: PageErrorProps) {
  const { t } = useTranslation('site');
  const status = error instanceof ApiError ? error.status : 0;
  if (status >= 400 && status < 500 && status !== 429) return <EmptyState title={missing.title}>{missing.hint}</EmptyState>;
  const reason = status === 429 ? 'busy' : 'failed';
  return (
    <EmptyState title={t(`pageError.${reason}.title`)} action={<Button size="sm" onClick={onRetry}>{t('retry', { ns: 'common' })}</Button>}>
      {t(`pageError.${reason}.hint`)}
    </EmptyState>
  );
}
