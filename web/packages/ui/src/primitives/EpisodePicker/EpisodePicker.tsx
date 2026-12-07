import { useId } from 'react';
import { Button } from '../Button';
import styles from './EpisodePicker.module.css';

/** Сколько серий ещё показываем отдельными кнопками; длиннее — ползунок и «−10 / +10»: сотня кнопок только мешает. */
const GRID_LIMIT = 60;

export interface EpisodePickerProps {
  /** Сколько серий отмечено. */
  value: number;
  /** Сколько серий показывать всего (общее число серий или вышедшие, если общее неизвестно). */
  max: number;
  /** До какой серии можно отметить (вышедшие). Серии дальше показаны, но недоступны: подсвечены красным и не нажимаются. По умолчанию — `max`. */
  available?: number;
  onValueChange: (value: number) => void;
  disabled?: boolean;
  /** Подписи приходят снаружи (i18n): `zero` — «С нуля», `last` — «Все серии», `group` — подпись группы, `slider` — подпись ползунка, `episode(n)` — подпись кнопки серии. */
  labels: { zero: string; last: string; group: string; slider: string; episode: (n: number) => string; minus10: string; plus10: string; unaired?: (n: number) => string };
}

/**
 * Быстрый выбор серии: «С нуля» и «Все серии» (до последней вышедшей), сетка кнопок 1…N (до 60 серий) или ползунок с «−10 / +10» (длиннее).
 * Отмеченные серии залиты, текущая выделена; нажатие на серию ставит прогресс ровно на неё.
 */
export function EpisodePicker({ value, max, available, onValueChange, disabled, labels }: EpisodePickerProps) {
  const id = useId();
  const limit = Math.min(available ?? max, max);
  const set = (n: number) => onValueChange(Math.min(Math.max(n, 0), limit));
  return (
    <div role="group" aria-label={labels.group} className={styles.root}>
      <div className={styles.quick}>
        <Button size="sm" disabled={disabled || value === 0} onClick={() => set(0)}>{labels.zero}</Button>
        {max > GRID_LIMIT && (
          <>
            <Button size="sm" disabled={disabled || value === 0} onClick={() => set(value - 10)}>{labels.minus10}</Button>
            <Button size="sm" disabled={disabled || value >= limit} onClick={() => set(value + 10)}>{labels.plus10}</Button>
          </>
        )}
        <Button size="sm" disabled={disabled || value >= limit} onClick={() => set(limit)}>{labels.last}</Button>
      </div>
      {max > 0 && max <= GRID_LIMIT ? (
        <div className={styles.grid}>
          {Array.from({ length: max }, (_, i) => i + 1).map((n) => (
            <button
              key={n}
              type="button"
              className={styles.ep}
              data-seen={n <= value || undefined}
              data-current={n === value || undefined}
              data-unaired={n > limit || undefined}
              aria-pressed={n === value}
              aria-label={n > limit ? (labels.unaired ?? labels.episode)(n) : labels.episode(n)}
              disabled={disabled || n > limit}
              onClick={() => set(n)}
            >
              {n}
            </button>
          ))}
        </div>
      ) : (
        max > GRID_LIMIT && (
          <input
            id={id}
            type="range"
            className={styles.range}
            min={0}
            max={limit}
            value={value}
            disabled={disabled}
            aria-label={labels.slider}
            aria-valuetext={`${value} / ${limit}`}
            onChange={(e) => set(Number(e.target.value))}
          />
        )
      )}
    </div>
  );
}
