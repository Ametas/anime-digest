import * as Popover from '@radix-ui/react-popover';
import clsx from 'clsx';
import { ChevronDown } from 'lucide-react';
import { type KeyboardEvent, useId, useRef, useState } from 'react';
import { Listbox, optionId } from './Listbox';
import styles from './Select.module.css';

export interface SelectOption {
  value: string;
  label: string;
}

export interface SelectProps {
  label: string;
  /** Скрыть подпись визуально, оставив для скринридера. */
  hideLabel?: boolean;
  options: readonly SelectOption[];
  value: string;
  onValueChange: (value: string) => void;
  disabled?: boolean;
  className?: string;
}

const PAGE = 8;
const TYPEAHEAD_MS = 700;

/**
 * Выпадающий список проекта: кнопка-комбобокс («select-only» из WAI-ARIA) и список с виртуализацией в поповере Radix.
 * Клавиатура: стрелки, Home/End, PageUp/PageDown, Enter и пробел выбирают, Escape закрывает, набор букв ищет пункт по началу названия.
 * Фокус всё время на кнопке; активный пункт читается через `aria-activedescendant`.
 */
export function Select({ label, hideLabel, options, value, onValueChange, disabled, className }: SelectProps) {
  const id = useId();
  const labelId = `${id}-label`;
  const listId = `${id}-list`;
  const [open, setOpen] = useState(false);
  const selectedIndex = Math.max(0, options.findIndex((o) => o.value === value));
  const [active, setActive] = useState(selectedIndex);
  const typed = useRef({ text: '', at: 0 });
  const current = options[selectedIndex];

  const show = (index = selectedIndex) => { setActive(index); setOpen(true); };
  const choose = (index: number) => { const o = options[index]; if (o) onValueChange(o.value); setOpen(false); };
  const move = (index: number) => setActive(Math.min(Math.max(index, 0), options.length - 1));

  const find = (char: string) => {
    const now = Date.now();
    const text = (now - typed.current.at > TYPEAHEAD_MS ? '' : typed.current.text) + char.toLowerCase();
    typed.current = { text, at: now };
    const from = text.length === 1 ? (open ? active : selectedIndex) + 1 : open ? active : selectedIndex;
    const order = Array.from({ length: options.length }, (_, i) => (from + i) % options.length);
    return order.find((i) => options[i]!.label.toLowerCase().startsWith(text));
  };

  const onKeyDown = (e: KeyboardEvent<HTMLButtonElement>) => {
    const step: Record<string, () => void> = {
      ArrowDown: () => (open ? move(active + 1) : show()),
      ArrowUp: () => (open ? move(active - 1) : show()),
      Home: () => (open ? move(0) : show(0)),
      End: () => (open ? move(options.length - 1) : show(options.length - 1)),
      PageDown: () => open && move(active + PAGE),
      PageUp: () => open && move(active - PAGE),
      Enter: () => (open ? choose(active) : show()),
      ' ': () => (open ? choose(active) : show()),
    };
    const run = step[e.key];
    if (run) { e.preventDefault(); run(); return; }
    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const hit = find(e.key);
      if (hit !== undefined) {
        e.preventDefault();
        if (open) setActive(hit);
        else show(hit);
      }
    }
  };

  return (
    <div data-field={hideLabel ? undefined : ''} className={clsx(styles.field, className)}>
      <span id={labelId} className={hideLabel ? styles.sr : styles.label}>{label}</span>
      <Popover.Root open={open} onOpenChange={(next) => (next ? show() : setOpen(false))}>
        <Popover.Trigger asChild>
          <button
            type="button"
            role="combobox"
            aria-haspopup="listbox"
            aria-expanded={open}
            aria-controls={listId}
            aria-labelledby={labelId}
            aria-activedescendant={open ? optionId(listId, active) : undefined}
            disabled={disabled}
            className={styles.trigger}
            onKeyDown={onKeyDown}
            onBlur={() => setOpen(false)}
          >
            <span className={styles.value}>{current?.label}</span>
            <ChevronDown aria-hidden="true" size={18} className={styles.chev} />
          </button>
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            role="presentation"
            align="start"
            sideOffset={6}
            collisionPadding={12}
            className={styles.panel}
            onOpenAutoFocus={(e) => e.preventDefault()}
          >
            <Listbox id={listId} labelledBy={labelId} options={options} value={value} active={active} onActive={setActive} onChoose={choose} />
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
    </div>
  );
}
