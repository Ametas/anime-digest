import { describe, expect, it } from 'vitest';
import { monthColumns } from './model';

const week = (start: string) => Array.from({ length: 7 }, (_, i) => ({ date: new Date(Date.parse(`${start}T00:00:00Z`) + i * 86_400_000).toISOString().slice(0, 10) }));

describe('подписи месяцев над картой', () => {
  it('первая подпись — над первой неделей, следующие — над неделей, где начался месяц', () => {
    const days = [...week('2026-10-26'), ...week('2026-11-02'), ...week('2026-11-09'), ...week('2026-11-30')];
    expect(monthColumns(days)).toEqual([{ column: 0, month: '2026-10' }, { column: 1, month: '2026-11' }, { column: 3, month: '2026-12' }]);
  });

  it('месяц, чьё первое число уже подписано, второй раз не подписывается', () => {
    expect(monthColumns(week('2026-12-07'))).toEqual([{ column: 0, month: '2026-12' }]);
  });
});
