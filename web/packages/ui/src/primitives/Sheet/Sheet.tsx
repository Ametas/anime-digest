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
  variant?: 'plain' | 'hero' | 'popup';
  /** `narrow`: узкая шторка для форм и настроек (до 40rem), а не широкая под карточку тайтла. */
  size?: 'default' | 'narrow' | 'cinema' | 'viewport';
  /** Полоса внизу, которая не прокручивается: итог и главное действие. */
  footer?: ReactNode;
  children: ReactNode;
}

/** Боковая шторка для карточки тайтла и подобного: фокус-ловушку, Esc и блокировку прокрутки даёт Radix Dialog. */
export function Sheet({ open, onOpenChange, title, description, closeLabel, variant = 'plain', size = 'default', footer, children }: SheetProps) {
  const popup = variant === 'popup';
  const hero = variant !== 'plain';
  const opener = useRef<HTMLElement | null>(null);
  const content = useRef<HTMLDivElement>(null);
  const dialog = (
    <Dialog.Content
      ref={content}
      className={clsx(styles.content, hero && styles.hero, popup && styles.popup, size === 'narrow' && styles.narrow, size === 'cinema' && styles.cinema, size === 'viewport' && styles.viewport)}
      // в hero первой кнопкой была бы «закрыть»: кольцо фокуса на ней при каждом открытии лишнее, фокус берёт сама шторка (Tab идёт дальше по порядку)
      onOpenAutoFocus={hero ? (e) => {
        e.preventDefault();
        if (popup && document.activeElement instanceof HTMLElement) opener.current = document.activeElement;
        content.current?.focus();
      } : undefined}
      onCloseAutoFocus={popup ? (event) => {
        if (opener.current?.isConnected) {
          event.preventDefault();
          opener.current.focus({ preventScroll: true });
        }
      } : undefined}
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
      {footer && <footer className={styles.foot}>{footer}</footer>}
    </Dialog.Content>
  );
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <Dialog.Portal>
        {popup ? (
          <Dialog.Overlay className={clsx(styles.overlay, styles.stage)}>{dialog}</Dialog.Overlay>
        ) : (
          <Dialog.Overlay className={styles.overlay} />
        )}
        {!popup && dialog}
      </Dialog.Portal>
    </Dialog.Root>
  );
}
