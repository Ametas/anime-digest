import { Reveal } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import styles from './SaveBar.module.css';

/** Полоса сохранения: выезжает снизу, как только появились правки, и держится на виду, пока экран прокручивают. */
export function SaveBar({ open, warning, children }: { open: boolean; /** Уходят без сохранения: предупреждение вместо спокойной подписи. */ warning?: ReactNode; children: ReactNode }) {
  return (
    <div className={styles.dock}>
      <Reveal open={open}>
        <div className={styles.bar}>
          {warning && <p role="alert" className={styles.warn}>{warning}</p>}
          {children}
        </div>
      </Reveal>
    </div>
  );
}
