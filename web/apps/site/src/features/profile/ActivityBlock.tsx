import { useTranslation } from '@anime-hub/i18n';
import { Button, Section } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { useOpenTitle } from '../diary';
import { mediaOf, wordsFor } from '../media';
import type { Profile } from './hooks';
import { eventLabel, whenLabel } from './model';
import styles from './Blocks.module.css';

/** «Недавнее»: лента изменений дневника с точкой по виду события; название тайтла открывает его. */
export function ActivityBlock({ items, aside }: { items: Profile['activity']; aside?: ReactNode }) {
  const { t, i18n } = useTranslation('site');
  const { openTitle } = useOpenTitle();
  const now = new Date();
  return (
    <Section plain title={t('profile.activity.title')} aside={aside}>
      <ol className={styles.timeline}>
        {items.map((e) => {
          const l = eventLabel(e);
          const context = wordsFor(mediaOf(e.title));
          const values = l.key === 'profile.activity.status' ? { status: t(`diary.status.${l.values.status}`, { defaultValue: String(l.values.status), context }) } : l.values;
          return (
            <li key={`${e.at}-${e.title.id}-${e.kind}`} className={styles.event}>
              <time dateTime={e.at} className={styles.when}>{whenLabel(e.at, now, i18n.language)}</time>
              <span className={styles.dot} data-kind={e.kind} aria-hidden="true" />
              <span className={styles.what}>
                <Button variant="row" className={styles.eventName} onClick={() => openTitle(e.title.id)}>{e.title.name}</Button>
                <span className={styles.meta}>{t(l.key, { ...values, context })}</span>
              </span>
            </li>
          );
        })}
      </ol>
    </Section>
  );
}

