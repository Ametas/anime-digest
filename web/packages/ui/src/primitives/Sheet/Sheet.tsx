import * as Dialog from '@radix-ui/react-dialog';
import { X } from 'lucide-react';
import type { ReactNode } from 'react';
import styles from './Sheet.module.css';

export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  /** Подпись кнопки закрытия: тексты приходят снаружи (i18n). */
  closeLabel: string;
  children: ReactNode;
}

/** Боковая шторка для карточки тайтла и подобного: фокус-ловушку, Esc и блокировку прокрутки даёт Radix Dialog. */
export function Sheet({ open, onOpenChange, title, description, closeLabel, children }: SheetProps) {
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.overlay} />
        <Dialog.Content className={styles.content} {...(description ? {} : { 'aria-describedby': undefined })}>
          <header className={styles.head}>
            <Dialog.Title className={styles.title}>{title}</Dialog.Title>
            <Dialog.Close className={styles.close} aria-label={closeLabel}><X aria-hidden="true" size={20} /></Dialog.Close>
          </header>
          {description && <Dialog.Description className={styles.desc}>{description}</Dialog.Description>}
          <div className={styles.body}>{children}</div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
