import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Field, useDebounce } from '@anime-hub/ui';
import { useState } from 'react';
import { type Picked, useTitleSearch } from './hooks';
import styles from './Awards.module.css';

/** Подбор тайтла по каталогу: поиск по названию, у результата видно год, тип и есть ли id Shikimori и франшиза. `pick` решает, что берём из результата. */
export function TitlePicker({ onPick, actionLabel, accept }: { onPick: (item: Picked) => void; actionLabel: string; accept: (item: Picked) => boolean }) {
  const { t } = useTranslation('admin');
  const [text, setText] = useState('');
  const q = useDebounce(text, 250);
  const found = useTitleSearch(q);
  return (
    <div className={styles.picker}>
      <Field label={t('awards.picker.search')} value={text} onChange={(e) => setText(e.target.value)} placeholder={t('awards.picker.placeholder')} />
      {found.isError && <p role="alert">{t('awards.picker.error')}</p>}
      {found.data && found.data.length === 0 && <p className={styles.muted}>{t('awards.picker.none')}</p>}
      <ul className={styles.hits}>
        {found.data?.map((item) => {
          const ok = accept(item);
          return (
            <li key={item.title_id} className={styles.hit}>
              <span className={styles.hitText}>
                <b>{item.name}</b>
                <span className={styles.muted}>{[item.kind?.toUpperCase(), item.year, item.shikimori_id ? `Shikimori ${item.shikimori_id}` : null].filter(Boolean).join(' · ')}</span>
              </span>
              {!ok && <Badge tone="off">{t('awards.picker.unusable')}</Badge>}
              <Button size="sm" disabled={!ok} onClick={() => onPick(item)}>{actionLabel}</Button>
            </li>
          );
        })}
      </ul>
    </div>
  );
}
