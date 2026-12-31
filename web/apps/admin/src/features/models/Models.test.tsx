import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { ConnectionsPanel } from './ConnectionsPanel';
import { parsePrices } from './prices';
import { costBuckets } from './spend';
import { UsagePanel } from './UsagePanel';

afterEach(() => vi.unstubAllGlobals());

const PATH = '/v1/admin/arena/connections';
const CHEAP = { id: 'cheap', protocol: 'openai', endpoint: 'https://shop.example/v1', models: ['ds', 'ds-pro'], from_env: false, key_tail: 'a1b2', prices: { ds: { input: 0.5, output: 2, cache_read: null } } };
const spend = (over: object = {}) => ({ requests: 1, failures: 0, input: 1000, output: 100, cache_read: 0, cache_write: 0, cost: 0, unpriced: 0, ...over });
const USAGE = {
  days: 30,
  total: spend({ requests: 13, failures: 1, cost: 3.5, unpriced: 2 }),
  by_day: [{ day: '2026-12-21', spend: spend() }, { day: '2026-12-22', spend: spend({ cost: 3.5 }) }],
  models: [
    { connection: 'cheap', key_tail: 'a1b2', model: 'cheap:ds', spend: spend({ requests: 5, cost: 1.5 }) },
    { connection: 'main', key_tail: 'ffff', model: 'main:ds', spend: spend({ requests: 6, cost: 2 }) },
    { connection: 'cheap', key_tail: 'a1b2', model: 'cheap:ds-pro', spend: spend({ requests: 2, unpriced: 2 }) },
  ],
  purposes: [{ purpose: 'channel', spend: spend({ requests: 13, cost: 3.5 }) }],
};

function api(items: object[] = [CHEAP], status = 200) {
  return stubApi((c) => {
    if (c.path === PATH) return c.method === 'PUT' && status !== 200 ? { status, body: { detail: 'taken' } } : { body: { writable: true, items, digest_model: null } };
    if (c.path.startsWith('/v1/admin/arena/usage')) return { body: USAGE };
    return undefined;
  });
}
const edit = async () => userEvent.click(await screen.findByRole('button', { name: 'Изменить' }));
const save = () => userEvent.click(screen.getByRole('button', { name: 'Сохранить' }));

describe('подключения моделей', () => {
  it('первое подключение через Anthropic Messages с несколькими моделями и скрытым ключом', async () => {
    const calls = api([]);
    await renderApp(<><UsagePanel /><ConnectionsPanel /></>);
    await userEvent.click(await screen.findByRole('button', { name: 'Добавить подключение' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Формат запросов' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Anthropic Messages · x-api-key' }));
    await userEvent.type(screen.getByLabelText('Название подключения'), 'fast');
    await userEvent.type(screen.getByLabelText('Base URL'), 'https://fast.example/v1');
    expect(screen.getByLabelText('API-ключ')).toHaveAttribute('type', 'password');
    await userEvent.type(screen.getByLabelText('API-ключ'), 'test-key');
    await userEvent.type(screen.getByLabelText(/ID моделей/), 'deepseek-a, deepseek-b');
    await save();
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({
      id: 'fast', previous: null, protocol: 'messages', endpoint: 'https://fast.example/v1', api_key: 'test-key', models: ['deepseek-a', 'deepseek-b'], prices: {}, remove: false,
    }));
    expect(screen.queryByLabelText('API-ключ')).toBeNull();
  });

  it('название меняется, ключ при этом не требуется', async () => {
    const calls = api();
    await renderApp(<><UsagePanel /><ConnectionsPanel /></>);
    await edit();
    const name = screen.getByLabelText('Название подключения');
    await userEvent.clear(name);
    await userEvent.type(name, 'main');
    expect(screen.getByLabelText('API-ключ')).not.toBeRequired();
    expect(screen.getByLabelText('API-ключ')).toHaveAttribute('placeholder', 'Оставить ключ …a1b2');
    await userEvent.type(screen.getByRole('textbox', { name: 'Вход, ds-pro' }), '1,5');
    await userEvent.type(screen.getByRole('textbox', { name: 'Ответ, ds-pro' }), '6');
    await save();
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toMatchObject({
      id: 'main', previous: 'cheap', api_key: null,
      prices: { ds: { input: 0.5, output: 2, cache_read: null }, 'ds-pro': { input: 1.5, output: 6, cache_read: null } },
    }));
  });

  it('занятое имя и неполная цена не уходят в API', async () => {
    const calls = api([CHEAP, { ...CHEAP, id: 'main', from_env: true }]);
    await renderApp(<><UsagePanel /><ConnectionsPanel /></>);
    await userEvent.click((await screen.findAllByRole('button', { name: 'Изменить' }))[0]!);
    const name = screen.getByLabelText('Название подключения');
    await userEvent.clear(name);
    await userEvent.type(name, 'main');
    await save();
    expect(await screen.findByRole('alert')).toHaveTextContent('Это имя уже занято');
    await userEvent.type(name, '2');
    await userEvent.clear(screen.getByRole('textbox', { name: 'Ответ, ds' }));
    await save();
    expect(await screen.findByRole('alert')).toHaveTextContent('Укажите цену входа и ответа числом');
    expect(calls.some((c) => c.method === 'PUT')).toBe(false);
  });

  it('у встроенного подключения имя постоянное', async () => {
    api([{ ...CHEAP, id: 'gemini', protocol: 'gemini' }]);
    await renderApp(<><UsagePanel /><ConnectionsPanel /></>);
    await edit();
    expect(screen.getByLabelText('Название подключения')).toHaveAttribute('readonly');
  });
});

describe('расходы на модели', () => {
  const names = async (table: string) => within(await screen.findByRole('table', { name: table })).getAllByRole('row').slice(1).map((r) => within(r).getAllByRole('cell')[0]!.textContent);

  it('по ключам с моделями внутри, по моделям и по задачам', async () => {
    api();
    await renderApp(<><UsagePanel /><ConnectionsPanel /></>);
    expect(await names('По ключам')).toEqual(['main · ключ …ffff', 'ds', 'cheap · ключ …a1b2', 'ds', 'ds-pro']);
    // цены нет: прочерк, а не ноль
    expect(within(screen.getByRole('table')).getAllByRole('row').at(-1)).toHaveTextContent('—');
    expect(screen.getByText(/У 2 запросов сумма неизвестна/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('radio', { name: 'По моделям' }));
    expect(await names('По моделям')).toEqual(['ds', 'ds-pro']);
    expect(screen.getAllByRole('row')[1]).toHaveTextContent('11');
    await userEvent.click(screen.getByRole('radio', { name: 'По задачам' }));
    expect(await names('По задачам')).toEqual(['Канал: дайджест и рубрики']);
  });

  it('период уходит в запрос', async () => {
    const calls = api();
    await renderApp(<><UsagePanel /><ConnectionsPanel /></>);
    await userEvent.click(await screen.findByRole('radio', { name: '7 дней' }));
    await vi.waitFor(() => expect(calls.filter((c) => c.path.startsWith('/v1/admin/arena/usage'))).toHaveLength(2));
  });
});

it('цены: дробь через запятую, пустой кэш, мусор отклоняется', () => {
  const draft = (input: string, output: string, cache = '') => ({ m: { input, output, cache } });
  expect(parsePrices(['m'], draft('0,27', '1.1', '0'))).toEqual({ m: { input: 0.27, output: 1.1, cache_read: 0 } });
  expect(parsePrices(['m'], draft('', ''))).toEqual({});
  expect(parsePrices(['m'], draft('1', ''))).toBeNull();
  expect(parsePrices(['m'], draft('-1', '2'))).toBeNull();
  expect(parsePrices([], draft('1', '2'))).toEqual({});
});

it('график покрывает весь период, неполный столбик — самый старый', () => {
  const days = Array.from({ length: 30 }, (_, i) => ({ day: `2026-12-${String(i + 1).padStart(2, '0')}`, spend: spend({ cost: 1 }) }));
  const { size, items } = costBuckets(days);
  expect([size, items.length, items[0], items.at(-1)?.cost]).toEqual([5, 6, { day: '2026-12-01', cost: 5 }, 5]);
  expect(costBuckets(days.slice(0, 8)).items.map((i) => i.cost)).toEqual([2, 2, 2, 2]);
  expect(costBuckets(days.slice(0, 9)).items.map((i) => i.cost)).toEqual([1, 2, 2, 2, 2]);
  expect(costBuckets([]).items).toEqual([]);
});
