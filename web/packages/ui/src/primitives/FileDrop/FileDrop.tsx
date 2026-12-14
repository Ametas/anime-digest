import type { DragEvent, ReactNode } from 'react';
import { useState } from 'react';
import styles from './FileDrop.module.css';

export interface FileDropProps {
  /** Подпись для скринридера: что выбирает пользователь. */
  label: string;
  /** Допустимые типы (`accept` у выбора файла и проверка при перетаскивании), например `image/*`. */
  accept?: string;
  /** Файлы выбраны (кнопкой, перетаскиванием); пустой выбор не вызывает. */
  onFiles: (files: File[]) => void;
  disabled?: boolean;
  className?: string;
  children: ReactNode;
}

/** Подходит ли тип файла под шаблон `accept` (`image/*`, `.png`, `image/png`). */
function matches(file: File, accept?: string): boolean {
  if (!accept) return true;
  return accept.split(',').map((a) => a.trim()).some((a) => {
    if (a.startsWith('.')) return file.name.toLowerCase().endsWith(a.toLowerCase());
    if (a.endsWith('/*')) return file.type.startsWith(a.slice(0, -1));
    return file.type === a;
  });
}

/**
 * Зона выбора файла: клик и клавиатура открывают системный выбор (нативный `input type=file` внутри подписи), файл можно перетащить. Вставка из буфера обмена —
 * отдельным хуком у экрана. Одна на проект.
 */
export function FileDrop({ label, accept, onFiles, disabled, className, children }: FileDropProps) {
  const [over, setOver] = useState(false);
  const take = (list: FileList | null) => {
    const files = Array.from(list ?? []).filter((f) => matches(f, accept));
    if (files.length > 0) onFiles(files);
  };
  const stop = (e: DragEvent) => { e.preventDefault(); };
  return (
    <label
      className={[styles.zone, over && styles.over, disabled && styles.disabled, className].filter(Boolean).join(' ')}
      onDragEnter={(e) => { stop(e); if (!disabled) setOver(true); }}
      onDragOver={stop}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => { stop(e); setOver(false); if (!disabled) take(e.dataTransfer.files); }}
    >
      <input
        className={styles.input}
        type="file"
        accept={accept}
        disabled={disabled}
        aria-label={label}
        onChange={(e) => { take(e.currentTarget.files); e.currentTarget.value = ''; }}
      />
      {children}
    </label>
  );
}
