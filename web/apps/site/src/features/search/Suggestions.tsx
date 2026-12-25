import { useTranslation } from '@anime-hub/i18n';
import { Button, Section } from '@anime-hub/ui';
import { type Media, wordsFor } from '../media/model';
import styles from './SearchScreen.module.css';

interface Props {
  media: Media;
  recent: string[];
  onPick: (query: string) => void;
}

/** Пока строка пуста: «Попробуйте» (примеры из переводов) и «Недавно» (последние запросы этого устройства). Нажатие подставляет запрос. */
export function Suggestions({ media, recent, onPick }: Props) {
  const { t } = useTranslation('site');
  const examples = t('search.examples', { returnObjects: true, context: wordsFor(media) }) as string[];
  const row = (items: string[]) => (
    <div className={styles.sugs}>
      {items.map((x) => <Button key={x} size="sm" onClick={() => onPick(x)}><span aria-hidden="true">&gt;</span> {x}</Button>)}
    </div>
  );
  return (
    <>
      <Section title={t('search.try')} aside={t('search.tryAside')}>{row(examples)}</Section>
      {recent.length > 0 && <Section title={t('search.recent')} aside={t('search.recentAside')}>{row(recent)}</Section>}
    </>
  );
}
