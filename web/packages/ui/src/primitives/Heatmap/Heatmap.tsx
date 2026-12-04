import type { CSSProperties } from 'react';
import styles from './Heatmap.module.css';

export interface HeatCell {
  key: string;
  /** Величина дня; ноль — пустая клетка. */
  value: number;
  /** Подсказка при наведении («4 дек.: 3 серии»). */
  title: string;
}

export interface HeatmapProps {
  /** Дни подряд, первый — понедельник: клетки раскладываются столбцами по 7 (неделя — столбец). */
  cells: readonly HeatCell[];
  /** Подписи месяцев: номер столбца-недели и текст. */
  monthLabels?: readonly { column: number; label: string }[];
  /** Подписи строк (7 штук, пустая строка — без подписи): «пн», «», «ср» … */
  rowLabels?: readonly string[];
  /** Подписи легенды (меньше/больше). */
  legend?: { less: string; more: string };
  /** Что показывает карта целиком, для скринридера (клетки — украшение). */
  'aria-label': string;
}

const LEVELS = 4;

/** Уровень клетки 0..4: ноль — пусто, остальное — доля от максимума. */
export function levelOf(value: number, max: number): number {
  if (value <= 0 || max <= 0) return 0;
  return Math.min(LEVELS, Math.max(1, Math.ceil((value / max) * LEVELS)));
}

/** Тепловая карта активности: неделя — столбец, день — клетка, насыщенность — число. Клетки — украшение, смысл несут `aria-label` и подсказки. */
export function Heatmap({ cells, monthLabels = [], rowLabels, legend, ...rest }: HeatmapProps) {
  const max = Math.max(0, ...cells.map((c) => c.value));
  const columns = Math.ceil(cells.length / 7);
  const style = { '--heat-cols': columns } as CSSProperties;
  return (
    <figure className={styles.heat} role="img" aria-label={rest['aria-label']} style={style}>
      {rowLabels && (
        <div className={styles.rows} aria-hidden="true">
          {rowLabels.map((l, i) => <span key={i}>{l}</span>)}
        </div>
      )}
      <div className={styles.body}>
        {monthLabels.length > 0 && (
          <div className={styles.months} aria-hidden="true">
            {monthLabels.map((m) => <span key={`${m.column}-${m.label}`} style={{ gridColumn: m.column + 1 }}>{m.label}</span>)}
          </div>
        )}
        <div className={styles.grid} aria-hidden="true">
          {cells.map((c, i) => <i key={c.key} style={{ '--c': Math.floor(i / 7) } as CSSProperties} className={`${styles.cell} ${styles[`l${levelOf(c.value, max)}`]}`} title={c.title} />)}
        </div>
        {legend && (
          <figcaption className={styles.legend} aria-hidden="true">
            {legend.less}
            {[0, 1, 2, 3, 4].map((l) => <i key={l} className={`${styles.cell} ${styles[`l${l}`]}`} />)}
            {legend.more}
          </figcaption>
        )}
      </div>
    </figure>
  );
}
