import { useTranslation } from '@anime-hub/i18n';
import { Section, SkeletonList } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { TitleList } from '../diary';
import styles from './Discover.module.css';

interface Props<T> {
  title: string;
  aside?: string;
  query: { isPending: boolean; data?: T[] };
  /** Сколько строк ждём: заглушка той же высоты. */
  rows: number;
  /** Что сказать, когда показать нечего. */
  empty: string;
  row: (item: T) => ReactNode;
  /** Кнопка или ссылка под списком. */
  children?: ReactNode;
}

/** Раздел главной со списком тайтлов: загрузка, сбой, пусто и сам список. */
export function TitleBlock<T>({ title, aside, query, rows, empty, row, children }: Props<T>) {
  const { t } = useTranslation('site');
  return (
    <Section title={title} aside={aside}>
      {query.isPending ? <SkeletonList rows={rows} trailing aria-label={t('home.blocks.loading')} />
        : !query.data ? <p role="alert">{t('home.blocks.error')}</p>
        : query.data.length === 0 ? <p className={styles.empty}>{empty}</p>
        : <TitleList>{query.data.map(row)}</TitleList>}
      {children && <div className={styles.more}>{children}</div>}
    </Section>
  );
}
