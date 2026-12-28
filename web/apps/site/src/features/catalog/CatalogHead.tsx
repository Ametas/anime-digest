import { PageHeader } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import styles from './Catalog.module.css';

/** Верх открытой страницы каталога: крошка, заголовок, вступление от API и действие под ним. */
export function CatalogHead({ crumb, title, intro, children }: { crumb: ReactNode; title: string; intro: string; children?: ReactNode }) {
  return (
    <div className={styles.head}>
      {crumb}
      <PageHeader title={title} />
      <p className={styles.intro}>{intro}</p>
      {children}
    </div>
  );
}
