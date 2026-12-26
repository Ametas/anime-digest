import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { TagsScreen } from './TagsScreen';

afterEach(() => vi.unstubAllGlobals());

const OVERVIEW = { vocab_version: 'v1', models: ['claude-sonnet-5-5'], titles_left_today: 540, max_run_titles: 300, vocabulary: [] };
const RUN = { id: 3, model: 'claude-sonnet-5-5', effort: 'low', vocab_version: 'v1', mode: 'pilot', status: 'done', planned: 2, done: 2, failed: 0, cost: 0.008, error: null, created_at: '2026-12-12T10:00:00Z', finished_at: '2026-12-12T10:01:00Z' };
const tag = (key: string, ru: string, extra: object = {}) => ({ tag: key, ru, kind: 'flag', level: null, confidence: 0.9, source: 'text', verdict: null, ...extra });
const ITEM = {
  title_id: 11, name: 'Врата Штейна', name_orig: 'Steins;Gate', year: 2011, kind: 'tv', genres: ['Триллер'], description: 'Про петли времени', in_diary: true, vibe: 'Мрачная фантастика', extra: ['микроволновка'],
  unknown: false, error: null, reviewed: false, missing: null,
  tags: [tag('time_loop', 'Петля времени'), tag('mystery', 'Тайна и детектив', { source: 'memory' }), tag('darkness', 'Мрачность', { kind: 'level', level: 2 })],
};
const METRICS = {
  titles: 2, failed: 1, error_reasons: [{ reason: 'boom', count: 1 }], unknown: 0, avg_tags: 3, memory_share: 0.33, cost: 0.008, cost_per_title: 0.004, cache_share: 0.8, avg_input_tokens: 700, avg_output_tokens: 450, reviewed_titles: 1, tags_reviewed: 3, precision: 0.67,
  precision_by_tag: [{ tag: 'mystery', ru: 'Тайна и детектив', ok: 0, wrong: 1 }], missing_notes: [{ title: 'Врата Штейна', missing: 'романтика' }], agreement: null,
  predictability: { rated_titles: 12, genres_corr: 0.21, tags_corr: 0.48 },
};

function api(over: { review?: object } = {}) {
  return stubApi((c) => {
    if (c.path === '/v1/admin/tags') return { body: OVERVIEW };
    if (c.path === '/v1/admin/tags/runs' && c.method === 'GET') return { body: [RUN] };
    if (c.path === '/v1/admin/tags/runs' && c.method === 'POST') return { status: 201, body: { ...RUN, id: 4, status: 'running', done: 0 } };
    if (c.path === '/v1/admin/tags/batch/preview') return { body: { titles: 3, pending_total: 3, given_up: 0, max_titles: 20000, estimated_cost: 0.0066 } };
    if (c.path === '/v1/admin/tags/batch' && c.method === 'POST') return { status: 201, body: { ...RUN, id: 5, mode: 'batch', status: 'running', done: 0, planned: 3 } };
    if (c.path === '/v1/admin/tags/manual/instructions') return { body: { text: 'ПРАВИЛА v3' } };
    if (c.path === '/v1/admin/tags/manual/next') return { body: { remaining: 7, count: 2, text: '### 1\nКарточка' } };
    if (c.path === '/v1/admin/tags/manual/import' && c.method === 'POST') return { status: 201, body: { run_id: 9, stored: 2, dropped_tags: 1, skipped_ids: 0, bad_lines: 0 } };
    if (c.path === '/v1/admin/tags/runs/3/titles') return { body: over.review ?? { items: [ITEM], total: 2, reviewed: 1 } };
    if (c.path === '/v1/admin/tags/runs/3/titles/11/review') return { body: { ...ITEM, reviewed: true } };
    if (c.path === '/v1/admin/tags/runs/3/metrics') return { body: METRICS };
    return undefined;
  });
}

describe('теги каталога в админке', () => {
  it('запуск прогона: модель, усилие и размер выборки уходят в API', async () => {
    const calls = api();
    await renderApp(<TagsScreen />);
    expect(await screen.findByText(/Сегодня можно разметить ещё 540 тайтлов/)).toBeInTheDocument();
    await userEvent.clear(screen.getByRole('spinbutton', { name: 'Из вашего дневника' }));
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Из вашего дневника' }), '20');
    await userEvent.clear(screen.getByRole('spinbutton', { name: 'Случайных популярных' }));
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Случайных популярных' }), '10');
    await userEvent.click(screen.getByRole('button', { name: 'Запустить прогон' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/tags/runs')?.body).toEqual({ model: 'claude-sonnet-5-5', effort: null, diary: 20, random: 10 }));
  });

  it('пакет: сначала оценка (сколько тайтлов и цена), и только потом запуск с теми же параметрами', async () => {
    const calls = api();
    await renderApp(<TagsScreen />);
    expect(screen.queryByRole('button', { name: /Запустить \(/ })).not.toBeInTheDocument();
    await userEvent.type(await screen.findByRole('spinbutton', { name: 'Сколько тайтлов' }), '3');
    await userEvent.click(screen.getByRole('button', { name: 'Оценить' }));
    expect(await screen.findByText(/В разметку уйдёт 3 из 3 ещё не размеченных тайтлов выборки, примерная цена/)).toBeInTheDocument();
    expect(calls.find((c) => c.path === '/v1/admin/tags/batch/preview')?.query).toBe('?model=claude-sonnet-5-5&limit=3');
    await userEvent.click(screen.getByRole('button', { name: 'Запустить (3)' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/tags/batch')?.body).toEqual({ model: 'claude-sonnet-5-5', effort: 'low', limit: 3 }));
  });

  it('пилот нового словаря: выбранные словарь и выборка идут и в оценку, и в запуск пакета', async () => {
    const calls = api();
    await renderApp(<TagsScreen />);
    await userEvent.click(await screen.findByRole('combobox', { name: 'Словарь тегов' }));
    await userEvent.click(await screen.findByRole('option', { name: 'v3 (кандидат)' }));
    await userEvent.type(screen.getByRole('spinbutton', { name: 'Пилот: случайных голов франшиз' }), '1000');
    await userEvent.click(screen.getByRole('button', { name: 'Оценить' }));
    await screen.findByText(/В разметку уйдёт 3 из 3/);
    expect(calls.find((c) => c.path === '/v1/admin/tags/batch/preview')?.query).toBe('?model=claude-sonnet-5-5&vocab_version=v3&sample_heads=1000');
    await userEvent.click(screen.getByRole('button', { name: 'Запустить (3)' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/tags/batch')?.body).toEqual({ model: 'claude-sonnet-5-5', effort: 'low', limit: null, vocab_version: 'v3', sample_heads: 1000 }));
  });

  it('раздел «Манга» идёт и в оценку, и в запуск', async () => {
    const calls = api();
    await renderApp(<TagsScreen />);
    await userEvent.click(await screen.findByRole('combobox', { name: 'Раздел' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Манга' }));
    await userEvent.click(screen.getByRole('button', { name: 'Оценить' }));
    await screen.findByText(/В разметку уйдёт 3 из 3/);
    expect(calls.find((c) => c.path === '/v1/admin/tags/batch/preview')?.query).toBe('?model=claude-sonnet-5-5&media=manga');
    await userEvent.click(screen.getByRole('button', { name: 'Запустить (3)' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/tags/batch')?.body).toEqual({ model: 'claude-sonnet-5-5', effort: 'low', limit: null, media: 'manga' }));
  });

  it('ручной пилот: инструкция, порция карточек и внесение ответа модели', async () => {
    const calls = api();
    await renderApp(<TagsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Инструкция для чата' }));
    expect(await screen.findByDisplayValue('ПРАВИЛА v3')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Взять порцию' }));
    expect(await screen.findByText('В порции 2, всего осталось неразмеченных: 7.')).toBeInTheDocument();
    expect(calls.find((c) => c.path === '/v1/admin/tags/manual/next')?.query).toBe('?vocab_version=v3&sample_heads=300&limit=40');
    await userEvent.click(screen.getByRole('textbox', { name: 'Ответ модели' }));
    await userEvent.paste('{"id": 1, "unknown": false, "tags": ["level_system"]}');
    await userEvent.click(screen.getByRole('button', { name: 'Внести ответ' }));
    expect(await screen.findByText(/Сохранено тайтлов: 2\. Отброшено чужих тегов: 1/)).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/tags/manual/import')?.body).toEqual({ vocab_version: 'v3', text: '{"id": 1, "unknown": false, "tags": ["level_system"]}', label: 'gpt' });
  });

  it('проверка: неотмеченные теги верные, отмеченные уходят как неверные вместе с «чего не хватает»', async () => {
    const calls = api();
    await renderApp(<TagsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: '№ 3' }));
    expect(await screen.findByRole('heading', { name: 'Врата Штейна' })).toBeInTheDocument();
    expect(screen.getByText('из вашего дневника')).toBeInTheDocument();
    expect(screen.getByText('Мрачная фантастика')).toBeInTheDocument();
    // уровни показаны числом, «по памяти» помечено
    expect(screen.getByRole('button', { name: 'Мрачность: 2: отметить неверным' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Тайна и детектив: отметить неверным' }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Чего не хватает' }), 'романтика');
    await userEvent.click(screen.getByRole('button', { name: 'Сохранить и дальше' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ wrong: ['mystery'], missing: 'романтика' }));
  });

  it('когда всё проверено, говорит об этом', async () => {
    api({ review: { items: [], total: 2, reviewed: 2 } });
    await renderApp(<TagsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: '№ 3' }));
    expect(await screen.findByText('Все тайтлы проверены')).toBeInTheDocument();
  });

  it('метрики: точность, польза тегов против жанров, расход, ошибки по тегам и заметки', async () => {
    api();
    await renderApp(<TagsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: '№ 3' }));
    expect(await screen.findByText('0,48 / 0,21')).toBeInTheDocument();
    expect(screen.getByText(/67\s?%/)).toBeInTheDocument();
    expect(screen.getByText('Кэш запроса')).toBeInTheDocument();
    expect(within(await screen.findByRole('table', { name: 'Ошибки прогона' })).getByText('boom')).toBeInTheDocument();
    expect(screen.getByText(/80\s?%/)).toBeInTheDocument();
    const table = await screen.findByRole('table', { name: 'Проверка по тегам' });
    expect(within(table).getByRole('row', { name: /Тайна и детектив/ })).toHaveTextContent('1');
    expect(screen.getByText(/романтика/)).toBeInTheDocument();
  });
});
