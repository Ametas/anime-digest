import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { CoveragePanel } from './CoveragePanel';
import { FeaturesPanel } from './FeaturesPanel';
import { ProvidersPanel } from './ProvidersPanel';
import { VibixPanel } from './VibixPanel';
import { QuarantineScreen } from './QuarantineScreen';

afterEach(() => vi.unstubAllGlobals());

const days = (today: [number, number], rest: [number, number] = [0, 0]) => Array.from({ length: 7 }, (_, i) => ({ day: `2026-12-0${7 - i}`, worker: i === 0 ? today[0] : rest[0], api: i === 0 ? today[1] : rest[1] }));
const provider = (over: object) => ({ provider: 'shikimori', enabled: true, default_enabled: true, unavailable: null, blocked_by_policy: false, policy: {}, health: { breaker: 'closed', ok_count: 12, error_count: 1, opened_count: 0, last_error: 'timeout', last_error_at: '2026-12-04T10:00:00Z', calls_by_day: days([5, 2], [1, 0]) }, ...over });

describe('каталог в админке', () => {
  it('источники: политика не допускает, предохранитель, последняя ошибка и запросы по дням', async () => {
    stubApi((c) => (c.path === '/v1/admin/catalog/providers' ? { body: { providers: [provider({}), provider({ provider: 'mal', enabled: false, default_enabled: false, unavailable: 'policy', blocked_by_policy: true, health: null })] } } : undefined));
    await renderApp(<ProvidersPanel />);
    const table = await screen.findByRole('table', { name: 'Источники' });
    const mal = within(table).getByRole('row', { name: /mal/ });
    expect(within(mal).getByText('политика не допускает')).toBeInTheDocument();
    expect(within(mal).getByRole('switch', { name: 'Источник mal' })).toBeDisabled();
    const shiki = within(table).getByRole('row', { name: /shikimori/ });
    expect(shiki).toHaveTextContent('работает');
    // сегодня воркер 5, пользователи 2; за семь дней воркер 5 + 6×1 = 11, пользователи 2
    expect(within(shiki).getAllByRole('cell')[3]).toHaveTextContent(/^7$/);
    await userEvent.click(within(shiki).getByRole('button', { name: 'shikimori' }));
    expect(await screen.findByText(/^timeout/)).toBeInTheDocument();
    expect(screen.getByText('5 / 2')).toBeInTheDocument();
    expect(screen.getByText('11 / 2')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Очистить источник/ })).toBeInTheDocument();
  });

  it('переключатель источника: выключение уходит в API, ответ обновляет таблицу, «Как в .env» снимает переключатель', async () => {
    let state = provider({ provider: 'kitsu' }) as Record<string, unknown>;
    const calls = stubApi((c) => {
      if (c.path === '/v1/admin/catalog/providers' && c.method === 'GET') return { body: { providers: [state] } };
      if (c.path === '/v1/admin/catalog/providers/kitsu' && c.method === 'PUT') {
        const enabled = (c.body as { enabled: boolean | null }).enabled;
        state = { ...state, enabled: enabled ?? state.default_enabled };
        return { body: { providers: [state] } };
      }
      return undefined;
    });
    await renderApp(<ProvidersPanel />, '/catalog?p=kitsu');
    const toggle = await screen.findByRole('switch', { name: 'Источник kitsu' });
    expect(toggle).toBeChecked();
    await userEvent.click(toggle);
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ enabled: false }));
    expect(calls.find((c) => c.method === 'PUT')?.headers.get('x-requested-with')).toBe('anime-hub');
    expect(await screen.findByText('в .env: включён')).toBeInTheDocument();
    expect(screen.getByRole('switch', { name: 'Источник kitsu' })).not.toBeChecked();
    await userEvent.click(screen.getByRole('button', { name: 'Как в .env' }));
    await vi.waitFor(() => expect(calls.filter((c) => c.method === 'PUT').at(-1)?.body).toEqual({ enabled: null }));
    await vi.waitFor(() => expect(screen.getByRole('switch', { name: 'Источник kitsu' })).toBeChecked());
    expect(screen.queryByText('в .env: включён')).toBeNull();
  });

  it('карантин: запись, похожие тайтлы и оба решения', async () => {
    const items = [{
      id: 3, provider: 'annict', external_id: 'x1', kind: 'ambiguous_match', detail: 'два кандидата', status: 'open', candidates: [], created_at: '2026-12-04T10:00:00Z',
      source: { name: 'Название от источника', name_orig: 'Source record', kind: 'tv', year: 2020, episodes_total: 12, url: 'https://example.org/t/x1', age_rating: null, cross_ids: ['mal:999'] },
      candidate_titles: [{ title_id: 7, name: 'Известный', name_orig: 'Known', kind: 'tv', year: 2019 }],
    }];
    const calls = stubApi((c) => (c.path === '/v1/admin/catalog/quarantine' ? { body: { items, open_total: 1 } } : c.path === '/v1/admin/catalog/quarantine/3/ignore' || c.path === '/v1/admin/catalog/pins' ? { status: 204 } : undefined));
    await renderApp(<QuarantineScreen />);
    expect(await screen.findByText('два кандидата')).toBeInTheDocument();
    // что пришло от источника и с чем конфликтует
    expect(screen.getByRole('heading', { name: 'Название от источника' })).toBeInTheDocument();
    expect(screen.getByText('Source record')).toBeInTheDocument();
    expect(screen.getByText(/tv · 2020 · 12 эп\./)).toBeInTheDocument();
    expect(screen.getByText('mal:999')).toBeInTheDocument();
    expect(screen.getByRole('region', { name: 'Похоже на тайтлы каталога' })).toHaveTextContent('Известный#7 · tv · 2019');
    expect(screen.getByText('неоднозначно')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Это он: Известный' }));
    await vi.waitFor(() => expect(calls.find((c) => c.path === '/v1/admin/catalog/pins')?.body).toMatchObject({ title_id: 7, provider: 'annict', external_id: 'x1' }));
    const skip = screen.getByRole('button', { name: 'Пропустить' });
    await vi.waitFor(() => expect(skip).toBeEnabled());
    await userEvent.click(skip);
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/catalog/quarantine/3/ignore')).toBe(true));
  });

  it('карантин без случаев говорит об этом', async () => {
    stubApi((c) => (c.path === '/v1/admin/catalog/quarantine' ? { body: { items: [], open_total: 0 } } : undefined));
    await renderApp(<QuarantineScreen />);
    expect(await screen.findByText('Открытых случаев нет.')).toBeInTheDocument();
  });

  it.each([
    ['dub_subscriptions', 'Подписка на русскую озвучку', 'в .env: выключен', 'Как в .env'],
    ['speech_server', 'Распознавание речи на сервере', 'По умолчанию выключено', 'Вернуть по умолчанию'],
    ['speech_device', 'Распознавание речи на устройстве', 'По умолчанию выключено', 'Вернуть по умолчанию'],
    ['diary_commands_preview', 'Команды дневника: только администраторы', 'По умолчанию выключено', 'Вернуть по умолчанию'],
    ['diary_commands', 'Команды дневника: всем', 'По умолчанию выключено', 'Вернуть по умолчанию'],
    ['diary_commands_voice', 'Голос в командах: всем', 'По умолчанию выключено', 'Вернуть по умолчанию'],
  ])('функции: включение и сброс %s', async (key, name, badge, reset) => {
    let state = { key, enabled: false, default_enabled: false };
    const calls = stubApi((c) => {
      if (c.path === '/v1/admin/features' && c.method === 'GET') return { body: { items: [state] } };
      if (c.path === `/v1/admin/features/${key}` && c.method === 'PUT') {
        const enabled = (c.body as { enabled: boolean | null }).enabled;
        state = { ...state, enabled: enabled ?? state.default_enabled };
        return { body: { items: [state] } };
      }
      return undefined;
    });
    await renderApp(<FeaturesPanel />);
    const toggle = await screen.findByRole('switch', { name });
    expect(toggle).not.toBeChecked();
    await userEvent.click(toggle);
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ enabled: true }));
    expect(await screen.findByText(badge)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: reset }));
    await vi.waitFor(() => expect(calls.filter((c) => c.method === 'PUT').at(-1)?.body).toEqual({ enabled: null }));
    await vi.waitFor(() => expect(screen.getByRole('switch', { name })).not.toBeChecked());
  });

  it('охват франшиз: числа, доли и таблица по источникам', async () => {
    stubApi((c) => (c.path === '/v1/admin/catalog/franchise-coverage'
      ? { body: { titles: 200, with_franchise: 150, alone: 50, alone_tv: 20, alone_with_slug: 7, alone_with_slug_tv: 5, alone_slug_known: 3, franchises: 60, multi: 40, multi_titles: 130, flag_main: 80, flag_side: 20, flag_unknown: 30, multi_with_unknown: 12, by_provider: [{ provider: 'shikimori', titles: 190, franchise_keys: 55 }, { provider: 'anilibria', titles: 40, franchise_keys: 5 }] } }
      : undefined));
    await renderApp(<CoveragePanel />);
    expect(await screen.findByText('75% от видимых')).toBeInTheDocument();
    expect(screen.getByText('Без франшизы')).toBeInTheDocument();
    expect(screen.getByText(/из них ТВ-сериалы: 20/)).toBeInTheDocument();
    expect(screen.getByText('Без франшизы, но Shikimori её называет')).toBeInTheDocument();
    expect(screen.getByText(/из них ТВ-сериалы: 5 · слаг известен каталогу: 3/)).toBeInTheDocument();
    expect(screen.getByText(/Франшиз с неизвестным признаком: 12/)).toBeInTheDocument();
    expect(screen.getByRole('cell', { name: 'shikimori' })).toBeInTheDocument();
  });
});

it('редактирует параметры Vibix одним запросом и предупреждает о сбросе страницы', async () => {
  const calls = stubApi((c) => c.path === '/v1/admin/catalog/vibix'
    ? { body: c.method === 'GET' ? { enabled: true, page_size: 100, interval_secs: 60 } : c.body }
    : undefined);
  await renderApp(<VibixPanel />);
  const toggle = await screen.findByRole('switch', { name: 'Синхронизировать каталог' });
  const size = screen.getByRole('spinbutton', { name: 'Записей на странице' });
  const interval = screen.getByRole('spinbutton', { name: 'Интервал запросов, с' });
  const save = screen.getByRole('button', { name: 'Сохранить настройки Vibix' });
  expect(save).toBeDisabled();
  expect(size).toHaveValue(100);
  expect(interval).toHaveValue(60);
  await userEvent.click(toggle);
  await userEvent.clear(size);
  await userEvent.type(size, '50');
  expect(screen.getByText(/обход начнётся заново/)).toBeInTheDocument();
  await userEvent.clear(interval);
  await userEvent.type(interval, '20');
  await userEvent.click(save);
  expect(calls.some((c) => c.method === 'PUT')).toBe(false);
  await userEvent.clear(interval);
  await userEvent.type(interval, '120');
  await userEvent.click(save);
  await vi.waitFor(() => expect(save).toBeDisabled());
  expect(calls.filter((c) => c.method === 'PUT').map((c) => c.body)).toEqual([{ enabled: false, page_size: 50, interval_secs: 120 }]);
  expect(toggle).not.toBeChecked();
});
