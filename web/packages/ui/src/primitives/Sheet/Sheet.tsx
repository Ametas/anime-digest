import * as Dialog from '@radix-ui/react-dialog';
import clsx from 'clsx';
import { ChevronLeft, X } from 'lucide-react';
import { memo, type ReactNode, useCallback, useRef } from 'react';
import { useDecorHold } from '../../hooks/decor';
import { type ReverseSwipe, useSwipe } from '../../hooks/useSwipe';
import { GroupedProvider } from '../SettingRow/grouped';
import { SheetClosing } from './closing';
import { SheetExpand } from './expand';
import styles from './Sheet.module.css';

export interface SheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description?: string;
  /** Подпись кнопки закрытия: тексты приходят снаружи (i18n). */
  closeLabel: string;
  /** Вернуться к тому, что было в шторке до перехода внутри неё. Есть и действие, и подпись — рядом с «закрыть» стоит стрелка. */
  onBack?: () => void;
  backLabel?: string;
  /** `hero`: без шапки, заголовок читает скринридер, а вид задаёт содержимое (обложка с названием поверх); кнопка закрытия плавает над ним. */
  /** `dock`: панель снизу, выросшая из нижнего меню; `footer` — ряд самого меню на прежнем месте, кнопка закрытия стоит в нём последней. */
  /** `center`: окно-диалог по содержимому: на телефоне прижато к низу, на широком экране стоит по центру; шапка и `footer` на месте, жестом не закрывается. */
  variant?: 'plain' | 'hero' | 'popup' | 'dock' | 'center';
  /** `narrow`: узкая шторка для форм и настроек (до 40rem), а не широкая под карточку тайтла. */
  size?: 'default' | 'narrow' | 'cinema' | 'viewport';
  /** Кнопки шапки слева от «закрыть» (только там, где шапка есть). */
  actions?: ReactNode;
  /** Полоса внизу, которая не прокручивается: итог и главное действие. */
  footer?: ReactNode;
  /** Подсказка о жесте закрытия; видна только на сенсорном экране. Скринридеру не нужна: у него есть кнопка. */
  hint?: string;
  /** Шторку закрыли жестом: подсказка больше не нужна. */
  onSwipe?: () => void;
  children: ReactNode;
}

/** Пока шторка уезжает, на ней остаётся то, что было открыто: данные снаружи к этому моменту уже сброшены, и без этого уезжала бы пустая. */
const Kept = memo(function Kept({ children }: { open: boolean; children: ReactNode }) { return children; }, (_, next) => !next.open);

/** Панель `dock` растёт в высоту сама, без масок: рамка и скругление остаются целыми. Для этого заранее нужна высота содержимого. */
function measure(el: HTMLElement) {
  const inner = el.querySelector<HTMLElement>(`.${styles.inner}`);
  if (inner) el.style.setProperty('--inner', `${inner.offsetHeight}px`);
}

/** Палец тянет панель вниз — она становится ниже; кнопки внизу остаются на месте. */
function lower(el: HTMLElement, shift: number | null) {
  el.style.setProperty('--swipe', `${shift ?? 0}px`);
  el.toggleAttribute('data-dragging', shift !== null);
}

/**
 * Боковая шторка для карточки тайтла и подобного: фокус-ловушку, Esc и блокировку прокрутки даёт Radix Dialog. Закрывается свайпом вправо: пальцем
 * по ней самой или двумя по тачпаду над любым местом экрана (панель `dock` — пальцем вниз). Обратный свайп по тачпаду раскрывает её в страницу, если
 * содержимое это умеет (`useSheetExpand`).
 */
export function Sheet({ open, onOpenChange, title, description, closeLabel, onBack, backLabel, variant = 'plain', size = 'default', actions, footer, hint, onSwipe, children }: SheetProps) {
  useDecorHold(open);
  const popup = variant === 'popup';
  const dock = variant === 'dock';
  const center = variant === 'center';
  const hero = variant !== 'plain' && !center;
  const back = (look: string | undefined, size: number) => onBack && backLabel && (
    <button type="button" className={look} aria-label={backLabel} onClick={onBack}><ChevronLeft aria-hidden="true" size={size} /></button>
  );
  const opener = useRef<HTMLElement | null>(null);
  const content = useRef<HTMLDivElement>(null);
  const expand = useRef<ReverseSwipe | null>(null);
  const setExpand = useCallback((next: ReverseSwipe | null) => {
    expand.current = next;
    content.current?.toggleAttribute('data-expandable', next !== null);
  }, []);
  const swipe = useSwipe({
    direction: dock ? 'down' : 'right',
    ...(dock ? { distance: 48, follow: lower } : {}),
    when: () => !popup && !center,
    // тачпадом боковая шторка закрывается из любого места экрана
    wheel: () => document.body,
    reverse: () => expand.current,
    onSwipe: () => { onSwipe?.(); onOpenChange(false); },
  });
  const attach = useCallback((el: HTMLDivElement | null) => {
    content.current = el;
    if (el) measure(el);
    return swipe(el);
  }, [swipe]);
  const dialog = (
    <Dialog.Content
      ref={attach}
      data-back={onBack ? '' : undefined}
      className={clsx(styles.content, hero && styles.hero, popup && styles.popup, dock && styles.dock, center && styles.center, hint && styles.hinted, size === 'narrow' && styles.narrow, size === 'cinema' && styles.cinema, size === 'viewport' && styles.viewport)}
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
      {hint && !dock && <p className={styles.hint} aria-hidden="true">{hint}</p>}
      {hero ? (
        <Dialog.Title className={styles.sr}>{title}</Dialog.Title>
      ) : (
        <header className={styles.head}>
          {back(styles.close, 20)}
          <Dialog.Title className={styles.title}>{title}</Dialog.Title>
          {actions}
          <Dialog.Close className={styles.close} aria-label={closeLabel}><X aria-hidden="true" size={20} /></Dialog.Close>
        </header>
      )}
      {description && <Dialog.Description className={styles.desc}>{description}</Dialog.Description>}
      <div className={styles.body}>
        {hero && !dock && (
          <div className={styles.float}>
            {back(clsx(styles.closeFloat, styles.backFloat), 18)}
            <Dialog.Close className={styles.closeFloat} aria-label={closeLabel}><X aria-hidden="true" size={18} /></Dialog.Close>
          </div>
        )}
        {/* шторка, открытая из карточки настроек, — отдельный экран: строки в ней снова сами по себе */}
        <GroupedProvider value={false}><SheetExpand value={setExpand}>
          {dock ? <div className={styles.inner}>{hint && <p className={styles.hint} aria-hidden="true">{hint}</p>}{children}</div> : children}
        </SheetExpand></GroupedProvider>
      </div>
      {footer && !dock && <footer className={styles.foot}>{footer}</footer>}
      {dock && (
        <div className={styles.bar}>
          {footer}
          <Dialog.Close className={styles.closeDock} aria-label={closeLabel}><X aria-hidden="true" size={20} /></Dialog.Close>
        </div>
      )}
    </Dialog.Content>
  );
  return (
    <Dialog.Root open={open} onOpenChange={onOpenChange}>
      <SheetClosing value={!open}>
        <Kept open={open}>
          <Dialog.Portal>
            {popup ? (
              <Dialog.Overlay className={clsx(styles.overlay, styles.stage, (size === 'cinema' || size === 'viewport') && styles.dark)}>{dialog}</Dialog.Overlay>
            ) : (
              <Dialog.Overlay className={styles.overlay} data-backdrop="" />
            )}
            {!popup && dialog}
          </Dialog.Portal>
        </Kept>
      </SheetClosing>
    </Dialog.Root>
  );
}
