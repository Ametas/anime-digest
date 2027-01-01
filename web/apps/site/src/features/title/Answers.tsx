import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { useId } from 'react';
import styles from './TitleScreen.module.css';

/** Короткие ответы готовыми фразами из API (те же, что в HTML для поисковиков). Сказать нечего — блока нет. */
export function Answers({ items = [] }: { items?: components['schemas']['Answer'][] }) {
  const { t } = useTranslation('site');
  const heading = useId();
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
