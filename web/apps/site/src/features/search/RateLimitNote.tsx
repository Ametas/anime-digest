import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import styles from './SearchScreen.module.css';

interface Props {
  /** Через сколько секунд источник или квота разрешат повторить (`null` — не сказали). */
  seconds: number | null;
  /** Сам повтор: вызывается один раз, когда отсчёт дошёл до нуля, и по кнопке. */
  onRetry: () => void;
}

/** Сообщение «слишком много запросов» с обратным отсчётом: когда время вышло, запрос повторяется сам, а кнопка «Повторить» остаётся на случай, если не сработало. */
export function RateLimitNote({ seconds, onRetry }: Props) {
  const { t } = useTranslation('site');
  const [left, setLeft] = useState(seconds);
  useEffect(() => {
    if (left === null) return;
    if (left <= 0) { onRetry(); return; }
    const timer = setTimeout(() => setLeft(left - 1), 1000);
    return () => clearTimeout(timer);
  }, [left, onRetry]);
  return (
    <p role="alert" className={styles.note}>
      {t('search.rateLimited')}
      {left !== null && left > 0 && <span> {t('search.retryIn', { seconds: left })}</span>}
      <Button size="sm" onClick={onRetry}>{t('search.retry')}</Button>
    </p>
  );
}
