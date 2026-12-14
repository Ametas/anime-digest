import * as Dialog from '@radix-ui/react-dialog';
import clsx from 'clsx';
import { X } from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import styles from './Sheet.module.css';

export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  /** Подпись кнопки закрытия: тексты приходят снаружи (i18n). */
  closeLabel: string;
  /** `hero`: без шапки, заголовок читает скринридер, а вид задаёт содержимое (обложка с названием поверх); кнопка закрытия плавает над ним. */
  variant?: 'plain' | 'hero';
  /** `narrow`: узкая шторка для форм и настроек (до 40rem), а не широкая под карточку тайтла. */
  size?: 'default' | 'narrow';
  children: ReactNode;
}

/** Боковая шторка для карточки тайтла и подобного: фокус-ловушку, Esc и блокировку прокрутки даёт Radix Dialog. */
export function Sheet({ open, onOpenChange, title, description, closeLabel, variant = 'plain', size = 'default', children }: SheetProps) {
  const hero = variant === 'hero';
  const content = useRef<HTMLDivElement>(null);
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        <Dialog.Overlay className={styles.overlay} />
        <Dialog.Content
          ref={content}
          className={clsx(styles.content, hero && styles.hero, size === 'narrow' && styles.narrow)}
          // в hero первой кнопкой была бы «закрыть»: кольцо фокуса на ней при каждом открытии лишнее, фокус берёт сама шторка (Tab идёт дальше по порядку)
          onOpenAutoFocus={hero ? (e) => { e.preventDefault(); content.current?.focus(); } : undefined}
          {...(description ? {} : { 'aria-describedby': undefined })}
        >
          {hero ? (
            <Dialog.Title className={styles.sr}>{title}</Dialog.Title>
          ) : (
            <header className={styles.head}>
              <Dialog.Title className={styles.title}>{title}</Dialog.Title>
              <Dialog.Close className={styles.close} aria-label={closeLabel}><X aria-hidden="true" size={20} /></Dialog.Close>
            </header>
          )}
          {description && <Dialog.Description className={styles.desc}>{description}</Dialog.Description>}
          <div className={styles.body}>
            {hero && (
              <div className={styles.float}>
                <Dialog.Close className={styles.closeFloat} aria-label={closeLabel}><X aria-hidden="true" size={18} /></Dialog.Close>
              </div>
            )}
            {children}
          </div>
        </Dialog.Content>
      </Dialog.Portal>
    </Dialog.Root>
  );
}
