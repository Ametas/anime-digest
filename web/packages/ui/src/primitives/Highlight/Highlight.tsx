import styles from './Highlight.module.css';

export interface HighlightProps {
  text: string;
  /** Что выделить (без учёта регистра); пусто — текст как есть. */
  query: string;
}

/** Текст с выделенным вхождением запроса (`<mark>`). Текст всегда выводится как текст, не как разметка. */
export function Highlight({ text, query }: HighlightProps) {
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
