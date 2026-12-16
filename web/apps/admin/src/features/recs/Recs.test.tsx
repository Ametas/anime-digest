import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { CoWatchPanel } from './CoWatchPanel';
import { RecsScreen } from './RecsScreen';

afterEach(() => vi.unstubAllGlobals());

const model = (key: string, extra: object = {}) => ({ key, percentile: 0.5, percentile_tune: 0.5, percentile_report: 0.5, median_rank: 100, hit10: 0.1, hit50: 0.2, hit50_tune: 0.2, hit50_report: 0.2, hit100: 0.3, hit50_by_popularity: [null, null, null], ...extra });
const report = {
  median_lookalikes: 37,
  franchises: [
    { name: 'Re:Zero', place: 812, place_interest: 95, place_co_watch: 40, pool: 4800, popularity: 0.99, lookalikes: 55, neighbors: [{ name: 'Shield Hero', similarity: 0.71 }], tags: [{ ru: 'Исекай', typical: true }, { ru: 'Политика и интриги', typical: false }] },
    { name: 'Frieren', place: 4, place_interest: 6, place_co_watch: 4, pool: 4800, popularity: 0.97, lookalikes: 2, neighbors: [], tags: [] },
  ],
  folds: 30, tune_folds: 14, report_folds: 16, skipped: 2, candidates: 8000, popularity_bounds: [1000, 50000], co_watch_titles: 40, history_titles: 52,
  models: [
    model('random'),
    model('popularity', { percentile: 0.7, hit50: 0.25 }),
    model('quality', { percentile: 0.66 }),
    model('interest_pop30', { percentile: 0.95, percentile_tune: 0.96, percentile_report: 0.94 }),
    model('full_k10', { percentile: 0.93 }),
    model('interest', { percentile: 0.9, median_rank: 40, hit10: 0.4, hit50: 0.62, hit100: 0.8, hit50_by_popularity: [0.5, 0.6, 0.75] }),
    model('full', { percentile: 0.92, median_rank: 32, hit10: 0.45, hit50: 0.66, hit100: 0.83, hit50_by_popularity: [0.55, 0.66, 0.77] }),
  ],
};

describe('оценка подбора в админке', () => {
  it('по кнопке считает оценку и показывает модель рядом с простыми правилами', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/recommendations/evaluation' ? { body: report } : { status: 404, body: {} }));
    await renderApp(<RecsScreen />);
    await userEvent.click(screen.getByRole('button', { name: 'Запустить оценку' }));
    const table = await screen.findByRole('table', { name: 'Оценка подбора' });
    expect(calls.some((c) => c.path === '/v1/admin/recommendations/evaluation')).toBe(true);
    for (const name of ['Случайно', 'По популярности', 'По оценке каталога', 'Только сходство, 40 соседей', 'Сходство (40) + популярность 0,30', 'Подбор целиком без «с этим смотрят»']) {
      expect(table).toHaveTextContent(name);
    }
    expect(table).toHaveTextContent('0,92');
    expect(table).toHaveTextContent('0,96 / 0,94');
    expect(table).toHaveTextContent(/66\s%/);
    expect(screen.getByText('30')).toBeInTheDocument();
    expect(screen.getByText('14 / 16')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Пересчитать' })).toBeInTheDocument();
    const breakdown = screen.getByRole('table', { name: 'Разбор по франшизам: что модель находила хуже всего' });
    expect(breakdown).toHaveTextContent('Re:Zero');
    expect(breakdown).toHaveTextContent('812 / 4 800');
    expect(breakdown).toHaveTextContent('Без популярности');
    expect(breakdown).toHaveTextContent('С «с этим смотрят» 0,6');
    expect(within(breakdown).getByRole('row', { name: /Re:Zero/ })).toHaveTextContent(/95\s*40/);
    expect(breakdown).toHaveTextContent('Shield Hero (0,71)');
    expect(breakdown).toHaveTextContent('Политика и интриги');
    expect(screen.getByText('37')).toBeInTheDocument();
  });

  it('умеет сравнивать словари на выборке пилота: передаёт словарь и ограничение каталога', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/recommendations/evaluation' ? { body: { ...report, vocab_version: 'v3', only_tagged_in: 'v3' } } : { status: 404, body: {} }));
    await renderApp(<RecsScreen />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Что считать' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Кандидат v3 на выборке пилота' }));
    await userEvent.click(screen.getByRole('button', { name: 'Запустить оценку' }));
    await screen.findByRole('table', { name: 'Оценка подбора' });
    expect(calls.find((c) => c.path === '/v1/admin/recommendations/evaluation')?.query).toBe('?vocab=v3&only_tagged_in=v3');
  });

  it('при коротком дневнике говорит, что оценивать нечего', async () => {
    stubApi(() => ({ body: { folds: 0, tune_folds: 0, report_folds: 0, skipped: 1, candidates: 8000, popularity_bounds: [], models: [], franchises: [], median_lookalikes: 0 } }));
    await renderApp(<RecsScreen />);
    await userEvent.click(screen.getByRole('button', { name: 'Запустить оценку' }));
    expect(await screen.findByText(/слишком мало для оценки/)).toBeInTheDocument();
    expect(screen.queryByRole('table')).toBeNull();
  });

  it('показывает ошибку, если расчёт не удался', async () => {
    stubApi(() => ({ status: 500, body: { detail: 'boom' } }));
    await renderApp(<RecsScreen />);
    await userEvent.click(screen.getByRole('button', { name: 'Запустить оценку' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось посчитать оценку');
  });

  it('«с этим смотрят»: показывает, сколько списков загружено, и запускает загрузку', async () => {
    const calls = stubApi((c) => {
      if (c.path !== '/v1/admin/recommendations/co-watch') return { status: 404, body: {} };
      return c.method === 'POST'
        ? { status: 202, body: { titles: 120, fetched: 0, with_list: 0, links: 0, running: true, queued: 90, processed: 3, failed: 1, last_error: 'provider limiter is busy', stopped: false } }
        : { body: { titles: 120, fetched: 30, with_list: 28, links: 410, running: false, queued: 0, processed: 0, failed: 0, last_error: null, stopped: false } };
    });
    await renderApp(<CoWatchPanel />);
    expect(await screen.findByText('410')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Загрузить списки Shikimori' }));
    expect(await screen.findByRole('button', { name: /Загружается/ })).toBeDisabled();
    expect(screen.getByText('3 / 90')).toBeInTheDocument();
    expect(screen.getByRole('status')).toHaveTextContent('provider limiter is busy');
    expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/recommendations/co-watch')).toBe(true);
  });
});
