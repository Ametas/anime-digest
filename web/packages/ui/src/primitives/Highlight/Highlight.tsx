import { Fragment } from 'react';
import styles from './Highlight.module.css';

export interface HighlightProps {
  text: string;
  /** Что выделить (без учёта регистра); пусто — текст как есть. */
  query?: string;
  /** Готовые куски вместо поиска: полуинтервалы `[start, end)` в символах Unicode, по порядку и без пересечений. */
  ranges?: readonly { start: number; end: number }[];
}

/** Текст с выделенным вхождением запроса или готовыми кусками (`<mark>`). Текст всегда выводится как текст, не как разметка. */
export function Highlight({ text, query = '', ranges }: HighlightProps) {
  if (ranges) {
    const chars = Array.from(text);
    return (
      <>
        {ranges.map(({ start, end }, i) => (
          <Fragment key={start}>
            {chars.slice(i ? ranges[i - 1]!.end : 0, start).join('')}
            <mark className={styles.mark}>{chars.slice(start, end).join('')}</mark>
          </Fragment>
        ))}
        {chars.slice(ranges.at(-1)?.end ?? 0).join('')}
      </>
    );
  }
  const q = query.trim().toLowerCase();
  const i = q ? text.toLowerCase().indexOf(q) : -1;
  if (i < 0) return <>{text}</>;
  return (
    <>
      {text.slice(0, i)}
      <mark className={styles.mark}>{text.slice(i, i + q.length)}</mark>
      {text.slice(i + q.length)}
    </>
  );
}
