import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { ArenaScreen } from './ArenaScreen';

afterEach(() => vi.unstubAllGlobals());

const STATUS = { ready: true, solo: false, models: 2, turns_left_today: 40, max_turns_per_battle: 6, personas: ['aya', 'rei', 'yuki', 'kai'] };
const turn = (idx: number, extra: object = {}) => ({ idx, prompt: idx === 1 ? 'что-то вроде Врат Штейна' : 'а помрачнее', a: { text: `ответ A${idx}` }, b: { text: `ответ B${idx}` }, cost_a: null, cost_b: null, created_at: '2026-12-11T10:00:00Z', ...extra });
const battle = (extra: object = {}) => ({ id: 7, created_at: '2026-12-11T10:00:00Z', turns: [turn(1)], solo: false, vote: null, reveal: null, can_continue: true, ...extra });
const rated = battle({
  vote: 'a',
  reveal: { model_a: 'claude-sonnet-5-5', model_b: 'gemini:g-test', effort_a: 'low', effort_b: null },
  can_continue: false,
  turns: [turn(1, { cost_a: { cost: 0.0073, latency_ms: 4200, usage: { input: 1000, output: 500, cache_read: 3000, cache_write: 0 } }, cost_b: { cost: null, latency_ms: 2100, usage: { input: 200, output: 50, cache_read: 0, cache_write: 0 } } })],
});

function api(over: { status?: object; battleView?: object; voteView?: object; startError?: boolean } = {}) {
  let view: object = over.battleView ?? battle();
  let effort: string | null = null;
  let site = 'claude-sonnet-5-5';
  const settings = () => ({ site_model: site, models: [{ model: 'claude-sonnet-5-5', provider: 'anthropic', supports_effort: true, effort }, { model: 'gemini:g-test', provider: 'gemini', supports_effort: false, effort: null }] });
  return stubApi((c) => {
    if (c.path === '/v1/admin/arena/connections') return { body: { writable: true, items: [], digest_model: null } };
    if (c.path === '/v1/admin/arena/settings' && c.method === 'GET') return { body: settings() };
    if (c.path === '/v1/admin/arena/settings' && c.method === 'PUT') { effort = (c.body as { effort: string | null }).effort; return { body: settings() }; }
    if (c.path === '/v1/admin/arena/site-model') { site = (c.body as { model: string }).model; return { body: settings() }; }
    if (c.path === '/v1/admin/arena') return { body: over.status ?? STATUS };
    if (c.path === '/v1/admin/arena/battles' && c.method === 'GET') return { body: { items: [{ id: 7, created_at: '2026-12-11T10:00:00Z', first_prompt: 'что-то вроде Врат Штейна', turns: 1, vote: null, model_a: null, model_b: null }] } };
    if (c.path === '/v1/admin/arena/stats') return { body: { models: [{ model: 'claude-sonnet-5-5', prompt_version: 'v3-mascot', effort: 'low', battles: 2, wins: 1, losses: 1, ties: 0, bad: 0, good: 0, avg_cost: 0.0073, avg_latency_ms: 4200, avg_output_tokens: 500, cache_share: 0.75, errors: 0 }] } };
    if (c.path === '/v1/admin/arena/battles' && c.method === 'POST') return over.startError ? { status: 429, body: { detail: 'too many requests' } } : { status: 201, body: view };
    if (c.path === '/v1/admin/arena/battles/7' && c.method === 'GET') return { body: view };
    if (c.path === '/v1/admin/arena/battles/7/vote') { view = over.voteView ?? rated; return { body: view }; }
    if (c.path === '/v1/admin/arena/battles/7/turns') { view = battle({ turns: [turn(1), turn(2)] }); return { body: view }; }
    return undefined;
  });
}

describe('арена моделей', () => {
  it('ни одной модели: предлагает добавить подключение', async () => {
    api({ status: { ready: false, solo: false, models: 0, turns_left_today: 60, max_turns_per_battle: 6, personas: [] } });
    await renderApp(<ArenaScreen />);
    expect(await screen.findByText('Не подключено ни одной модели')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Спросить обе модели' })).toBeNull();
  });

  it('запрос уходит в API, ответы A и B видны без названий моделей, оценка раскрывает модели, цену и задержку', async () => {
    const calls = api();
    await renderApp(<ArenaScreen />);
    await userEvent.type(await screen.findByRole('textbox', { name: 'Запрос' }), 'что-то вроде Врат Штейна');
    await userEvent.click(screen.getByRole('button', { name: 'Спросить обе модели' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/arena/battles')?.body).toEqual({ text: 'что-то вроде Врат Штейна', persona: 'aya', models: [] }));

    const a = await screen.findByRole('region', { name: 'A' });
    const b = screen.getByRole('region', { name: 'B' });
    expect(within(a).getByText('ответ A1')).toBeInTheDocument();
    expect(within(b).getByText('ответ B1')).toBeInTheDocument();
    // слепота: названий моделей и расходов на экране нет
    expect(within(a).queryByText('claude-sonnet-5-5')).toBeNull();
    expect(within(b).queryByText('gemini:g-test')).toBeNull();
    expect(screen.queryByTestId('cost-A')).toBeNull();

    await userEvent.click(screen.getByRole('button', { name: 'A лучше' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/arena/battles/7/vote')?.body).toEqual({ vote: 'a' }));
    expect(await within(await screen.findByRole('region', { name: 'A' })).findByText('claude-sonnet-5-5')).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'B' })).getByText('gemini:g-test')).toBeInTheDocument();
    // усилие раскрывается вместе с моделью: у Claude low, у Gemini такой настройки нет
    expect(within(screen.getByRole('region', { name: 'A' })).getByText('low (быстро)')).toBeInTheDocument();
    expect(screen.getByTestId('cost-A')).toHaveTextContent(/0,0073/);
    expect(screen.getByTestId('cost-A')).toHaveTextContent('4,2 с');
    expect(screen.getByTestId('cost-A')).toHaveTextContent(/из кэша 3\s000/);
    // цена Gemini неизвестна: прочерк, а не ноль
    expect(screen.getByTestId('cost-B')).toHaveTextContent('—');
    // оценённый диалог закрыт: ни кнопок оценки, ни поля уточнения
    expect(screen.queryByRole('button', { name: 'B лучше' })).toBeNull();
    expect(screen.queryByRole('textbox', { name: /Уточнить/ })).toBeNull();
    expect(screen.getByRole('status')).toHaveTextContent('Лучше A');
  });

  it('одна модель: один ответ с названием модели сразу, оценка «хорошо» или «плохо»', async () => {
    const solo = { solo: true, reveal: { model_a: 'deepseek:flash', model_b: null, effort_a: null, effort_b: null }, turns: [turn(1, { b: { text: null, error: null } })] };
    const calls = api({
      status: { ...STATUS, solo: true, models: 1 },
      battleView: battle(solo),
      voteView: battle({ ...solo, vote: 'good', can_continue: false }),
    });
    await renderApp(<ArenaScreen />);
    expect(await screen.findByText(/Подключена одна модель/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('combobox', { name: 'Характер маскота' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Рэй' }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Запрос' }), 'что-то вроде Врат Штейна');
    await userEvent.click(screen.getByRole('button', { name: 'Спросить модель' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/arena/battles')?.body).toEqual({ text: 'что-то вроде Врат Штейна', persona: 'rei', models: [] }));
    const answer = await screen.findByRole('region', { name: 'Ответ' });
    expect(within(answer).getByText('ответ A1')).toBeInTheDocument();
    expect(within(answer).getByText('deepseek:flash')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'B' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'A лучше' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Хорошо' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/arena/battles/7/vote')?.body).toEqual({ vote: 'good' }));
    expect(await screen.findByRole('status')).toHaveTextContent('Хороший ответ');
  });

  it('выбранная одна модель из нескольких — одиночный вопрос именно ей', async () => {
    const calls = api();
    await renderApp(<ArenaScreen />);
    expect(await screen.findByRole('button', { name: 'Спросить обе модели' })).toBeInTheDocument();
    await userEvent.click(await screen.findByRole('button', { name: 'gemini:g-test' }));
    expect(screen.getByRole('button', { name: 'Спросить модель' })).toBeInTheDocument();
    await userEvent.type(screen.getByRole('textbox', { name: 'Запрос' }), 'что-то вроде Врат Штейна');
    await userEvent.click(screen.getByRole('button', { name: 'Спросить модель' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/arena/battles')?.body).toEqual({ text: 'что-то вроде Врат Штейна', persona: 'aya', models: ['gemini:g-test'] }));
  });

  it('уточнение отправляется в тот же диалог и добавляет ход', async () => {
    const calls = api();
    await renderApp(<ArenaScreen />);
    await userEvent.type(await screen.findByRole('textbox', { name: 'Запрос' }), 'что-то вроде Врат Штейна');
    await userEvent.click(screen.getByRole('button', { name: 'Спросить обе модели' }));
    await userEvent.type(await screen.findByRole('textbox', { name: /Уточнить/ }), 'а помрачнее');
    await userEvent.click(screen.getByRole('button', { name: 'Отправить' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/arena/battles/7/turns')?.body).toEqual({ text: 'а помрачнее' }));
    expect((await screen.findAllByRole('region', { name: 'A' }))).toHaveLength(2);
    expect(screen.getByText('ответ B2')).toBeInTheDocument();
  });

  it('упавшая сторона показывает ошибку, лимит дня объявляется в поле запроса', async () => {
    api({ battleView: battle({ turns: [turn(1, { a: { text: null, error: 'anthropic answered 529' } })] }) });
    await renderApp(<ArenaScreen />);
    await userEvent.type(await screen.findByRole('textbox', { name: 'Запрос' }), 'запрос');
    await userEvent.click(screen.getByRole('button', { name: 'Спросить обе модели' }));
    expect(await screen.findByText(/Модель не ответила: anthropic answered 529/)).toBeInTheDocument();
  });

  it('ошибка запуска (лимит дня) показана у поля', async () => {
    api({ startError: true });
    await renderApp(<ArenaScreen />);
    await userEvent.type(await screen.findByRole('textbox', { name: 'Запрос' }), 'запрос');
    await userEvent.click(screen.getByRole('button', { name: 'Спросить обе модели' }));
    expect(await screen.findByText(/Не получилось: too many requests/)).toBeInTheDocument();
  });

  it('сводка и история: у неоценённого диалога моделей нет', async () => {
    api();
    await renderApp(<ArenaScreen />);
    const stats = await screen.findByRole('table', { name: 'Сводка по моделям' });
    expect(within(stats).getByRole('row', { name: /claude-sonnet-5-5/ })).toHaveTextContent(/75\s?%/);
    expect(within(stats).getByRole('row', { name: /claude-sonnet-5-5/ })).toHaveTextContent('v3-mascot');
    const history = await screen.findByRole('table', { name: 'История' });
    expect(within(history).getByRole('row', { name: /Врат Штейна/ })).toHaveTextContent('вслепую');
  });

  it('усилие Claude выбирается в настройках: у Gemini выбора нет, сохранение уходит в API, «По умолчанию» снимает его', async () => {
    const calls = api();
    await renderApp(<ArenaScreen />);
    const select = await screen.findByRole('combobox', { name: 'Усилие claude-sonnet-5-5' });
    // для Gemini настройки нет
    expect(screen.queryByRole('combobox', { name: /gemini/ })).toBeNull();
    await userEvent.click(select);
    await userEvent.click(await screen.findByRole('option', { name: 'low (быстро)' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.path === '/v1/admin/arena/settings')?.body).toEqual({ model: 'claude-sonnet-5-5', effort: 'low' }));
    await vi.waitFor(() => expect(screen.getByRole('combobox', { name: 'Усилие claude-sonnet-5-5' })).toHaveTextContent('low'));
    await userEvent.click(screen.getByRole('combobox', { name: 'Усилие claude-sonnet-5-5' }));
    await userEvent.click(await screen.findByRole('option', { name: 'По умолчанию' }));
    await vi.waitFor(() => expect(calls.filter((c) => c.method === 'PUT').at(-1)?.body).toEqual({ model: 'claude-sonnet-5-5', effort: null }));
  });

  it('модель маскота на сайте выбирается в настройках из подключённых', async () => {
    const calls = api();
    await renderApp(<ArenaScreen />);
    const select = await screen.findByRole('combobox', { name: 'Модель маскота на сайте' });
    expect(select).toHaveTextContent('claude-sonnet-5-5');
    await userEvent.click(select);
    await userEvent.click(await screen.findByRole('option', { name: 'gemini:g-test' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/arena/site-model')?.body).toEqual({ model: 'gemini:g-test' }));
    await vi.waitFor(() => expect(screen.getByRole('combobox', { name: 'Модель маскота на сайте' })).toHaveTextContent('gemini:g-test'));
  });
});

it('первое подключение через Anthropic Messages с несколькими моделями и скрытым ключом', async () => {
  const calls = api({ status: { ...STATUS, ready: false, models: 0 } });
  await renderApp(<ArenaScreen />);
  await userEvent.click(await screen.findByRole('button', { name: 'Добавить подключение' }));
  await userEvent.click(screen.getByRole('combobox', { name: 'Формат запросов' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Anthropic Messages · x-api-key' }));
  await userEvent.type(screen.getByLabelText('Название подключения'), 'fast');
  await userEvent.type(screen.getByLabelText('Base URL'), 'https://fast.example/v1');
  expect(screen.getByLabelText('API-ключ')).toHaveAttribute('type', 'password');
  await userEvent.type(screen.getByLabelText('API-ключ'), 'test-key');
  await userEvent.type(screen.getByLabelText(/ID моделей/), 'deepseek-a, deepseek-b');
  await userEvent.click(screen.getByRole('button', { name: 'Сохранить' }));
  await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT' && c.path.endsWith('/connections'))?.body).toMatchObject({
    id: 'fast', protocol: 'messages', endpoint: 'https://fast.example/v1', api_key: 'test-key', models: ['deepseek-a', 'deepseek-b'],
  }));
  expect(screen.queryByLabelText('API-ключ')).toBeNull();
});
