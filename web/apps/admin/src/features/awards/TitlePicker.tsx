import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, useDebounce } from '@anime-hub/ui';
import { useState } from 'react';
import { type Media, type Picked, useTitleSearch } from './hooks';
import styles from './Awards.module.css';

/** Почему результат нельзя взять: ключ причины в `awards.picker.blocked`; `null` — можно. */
export type Blocked = 'added' | 'noShikimori' | 'noFranchise';

/**
 * Подбор тайтла по каталогу: поиск по названию, результаты в прокручиваемом окне (сервер отдаёт не больше 12), у каждого год, тип и,
 * если взять нельзя, понятная причина. `blocked` решает, можно ли взять результат.
 */
export function TitlePicker({ media = 'anime', onPick, actionLabel, blocked }: { media?: Media; onPick: (item: Picked) => void; actionLabel: string; blocked: (item: Picked) => Blocked | null }) {
  const { t } = useTranslation('admin');
  const [text, setText] = useState('');
  const q = useDebounce(text, 250);
  const found = useTitleSearch(q, media);
  return (
    <div className={styles.picker}>
      <Field label={t('awards.picker.search')} value={text} onChange={(e) => setText(e.target.value)} placeholder={t('awards.picker.placeholder')} />
      {found.isError && <p role="alert">{t('awards.picker.error')}</p>}
      {found.data && found.data.length === 0 && <p className={styles.muted}>{t('awards.picker.none')}</p>}
      {found.data && found.data.length > 0 && (
        <>
          <ul className={styles.hits} aria-label={t('awards.picker.results')}>
            {found.data.map((item) => {
              const why = blocked(item);
              return (
                <li key={item.title_id} className={styles.hit}>
                  <span className={styles.hitText}>
                    <b>{item.name}</b>
                    <span className={styles.muted}>{[item.kind?.toUpperCase(), item.year].filter(Boolean).join(' · ')}</span>
                    {why && <span className={styles.why}>{t(`awards.picker.blocked.${why}`)}</span>}
                  </span>
                  <Button size="sm" disabled={why !== null} onClick={() => onPick(item)}>{actionLabel}</Button>
                </li>
              );
            })}
          </ul>
          {found.data.length >= 12 && <p className={styles.muted}>{t('awards.picker.capped')}</p>}
        </>
      )}
    </div>
  );
}
