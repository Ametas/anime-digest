import { useTranslation } from '@anime-hub/i18n';
import { useId } from 'react';
import { useAnswers } from './hooks';
import styles from './TitleScreen.module.css';

/** Короткие ответы готовыми фразами из API (те же, что в HTML для поисковиков). Сказать нечего — блока нет. */
export function TitleAnswers({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const heading = useId();
  const items = useAnswers(id).data?.items ?? [];
  if (items.length === 0) return null;
  return (
    <section className={styles.sec} aria-labelledby={heading}>
      <h2 id={heading}>{t('titlePage.answers')}</h2>
      {items.map((a) => (
        <div key={a.question} className={styles.answer}>
          <h3>{a.question}</h3>
          <p>{a.answer}</p>
        </div>
      ))}
    </section>
  );
}
