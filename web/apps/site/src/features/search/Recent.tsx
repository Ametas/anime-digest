import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import styles from './SearchScreen.module.css';

/** Последние запросы этого устройства под пустой строкой; нажатие подставляет запрос. */
export function Recent({ recent, onPick }: { recent: string[]; onPick: (query: string) => void }) {
  const { t } = useTranslation('site');
  if (recent.length === 0) return null;
  return (
    <div className={styles.sugs} role="group" aria-label={t('search.recent')}>
      <span>{t('search.recent')}</span>
      {recent.map((x) => <Button key={x} size="sm" onClick={() => onPick(x)}>{x}</Button>)}
    </div>
  );
}
