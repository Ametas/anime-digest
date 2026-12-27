import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { ScheduleScreen } from './ScheduleScreen';
import { addDays, todayIn, weekStart } from './model';
import { TodaySlab } from './TodaySlab';

const today = todayIn('UTC');
const brief = (id: number, name: string) => ({ id, name, name_orig: name, release_status: 'ongoing', episodes_aired: 5, episodes_total: null, sources: [] });
const item = (id: number, name: string, extra: object = {}) => ({
  at: `${today}T00:30:00Z`, episode: 4, kind: 'air_jp', precision: 'exact', title: brief(id, name), ...extra,
});

interface Call { method: string; path: string; query: URLSearchParams; body: unknown }

/** Мини-API: профиль и расписание (события только сегодня), запись вызовов. */
function fakeApi(opts: { items?: object[]; approximate?: boolean } = {}) {
  const calls: Call[] = [];
  const items = opts.items ?? [
    item(1, 'Бездомный бог', { status: 'watching', progress: 3 }),
    item(2, 'Монстр', { precision: 'day' }),
    item(3, 'Ким', { status: 'completed', progress: 12 }),
    item(4, 'Вариант в озвучке', { kind: 'dub_ru', status: 'watching', progress: 4 }),
  ];
  const fetchImpl = async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const call: Call = { method: req.method, path: url.pathname.replace('/api', ''), query: url.searchParams, body: req.method === 'GET' ? null : await req.clone().json().catch(() => null) };
    calls.push(call);
    const ok = (body: unknown) => new Response(JSON.stringify(body), { status: 200, headers: { 'content-type': 'application/json' } });
    switch (`${req.method} ${call.path}`) {
      case 'GET /v1/me': return ok({ id: 1, timezone: 'UTC' });
      case 'GET /v1/me/schedule': {
        const from = call.query.get('from')!;
        const to = call.query.get('to')!;
        const days = [];
        for (let d = from; d <= to; d = addDays(d, 1)) days.push({ date: d, items: d === today ? items : [] });
        return ok({ approximate: opts.approximate ?? false, days, from, to, timezone: 'UTC' });
      }
      case 'PATCH /v1/me/diary/entries/1': return ok({});
      case 'POST /v1/me/diary/entries': return ok({ created: true, entry: { status: 'planned' } });
      default: return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
    }
  };
  return { calls, fetchImpl };
}

/** Показывает адрес: по нему видно, какая шторка открыта (`?title=`). */
function Where() {
  return <output aria-label="адрес">{useLocation().search}</output>;
}

async function renderUi(api: ReturnType<typeof fakeApi>, ui: React.ReactNode) {
  vi.stubGlobal('fetch', api.fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter>{ui}</MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('экран расписания', () => {
  it('переключается на расписание всего каталога и помнит выбор', async () => {
    const api = fakeApi();
    const { unmount } = await renderUi(api, <ScheduleScreen />);
    const asked = () => api.calls.filter((c) => c.path === '/v1/me/schedule').map((c) => c.query.get('scope'));
    expect(await screen.findByRole('radio', { name: 'Моё' })).toBeChecked();
    await vi.waitFor(() => expect(asked()).toEqual(['mine']));
    await userEvent.click(screen.getByRole('radio', { name: 'Всё' }));
    await vi.waitFor(() => expect(asked()).toEqual(['mine', 'catalog']));
    unmount();
    const again = fakeApi();
    await renderUi(again, <ScheduleScreen />);
    expect(await screen.findByRole('radio', { name: 'Всё' })).toBeChecked();
    localStorage.clear();
  });

  it('открывается на неделе с сегодняшним днём: вкладки со счётчиками, строки дня', async () => {
    await renderUi(fakeApi(), <ScheduleScreen />);
    const tab = await screen.findByRole('tab', { selected: true });
    expect(tab).toHaveAttribute('aria-current', 'date');
    expect(await screen.findByText('Бездомный бог')).toBeInTheDocument();
    expect(tab).toHaveTextContent('4');
    expect(screen.getAllByRole('tab')).toHaveLength(7);
    expect(screen.getByText('в течение дня')).toBeInTheDocument();
    expect(screen.getByText(/озвучка/)).toBeInTheDocument();
  });

  it('«Отметить серию 4» шлёт абсолютное значение и перезапрашивает расписание', async () => {
    const api = fakeApi();
    await renderUi(api, <ScheduleScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Отметить серию 4: Бездомный бог' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'PATCH')?.body).toEqual({ progress: 4 }));
    await vi.waitFor(() => expect(api.calls.filter((c) => c.path === '/v1/me/schedule').length).toBeGreaterThan(1));
  });

  it('серия, уже отмеченная в дневнике, недоступна для отметки', async () => {
    await renderUi(fakeApi(), <ScheduleScreen />);
    expect(await screen.findByRole('button', { name: 'Отметить серию 4: Вариант в озвучке' })).toBeDisabled();
  });

  it('запись с другим статусом — метка, тайтл вне дневника — «В дневник»', async () => {
    const api = fakeApi();
    await renderUi(api, <ScheduleScreen />);
    expect(await screen.findByText('в дневнике: просмотрено')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Добавить в дневник: Монстр' }));
    await vi.waitFor(() => expect(api.calls.find((c) => c.method === 'POST')?.body).toMatchObject({ title_id: 2, status: 'planned' }));
  });

  it('карточка серии: постер на месте, тайтл открывается кнопкой-названием (она растянута на всю карточку)', async () => {
    const api = fakeApi({ items: [item(1, 'Бездомный бог', { status: 'watching', progress: 3, title: { ...brief(1, 'Бездомный бог'), poster_url: 'https://shikimori.io/p.jpg' } })] });
    await renderUi(api, <><ScheduleScreen /><Where /></>);
    const name = await screen.findByRole('button', { name: 'Бездомный бог' });
    expect(name.closest('li')?.querySelector('img')).toHaveAttribute('src', 'https://shikimori.io/p.jpg');
    await userEvent.click(name);
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?title=1');
  });

  it('приблизительное расписание сопровождается пояснением', async () => {
    await renderUi(fakeApi({ approximate: true }), <ScheduleScreen />);
    expect(await screen.findByRole('note')).toHaveTextContent('Расписание приблизительное');
  });

  it('день без серий — понятное сообщение; стрелки двигают неделю, «Сегодня» возвращает', async () => {
    const api = fakeApi();
    await renderUi(api, <ScheduleScreen />);
    await screen.findByText('Бездомный бог');
    await userEvent.click(screen.getByRole('button', { name: 'Следующая неделя' }));
    const next = addDays(weekStart(today), 7);
    await vi.waitFor(() => expect(api.calls.some((c) => c.path === '/v1/me/schedule' && c.query.get('from') === next)).toBe(true));
    expect(await screen.findByText('В этот день серий нет')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Сегодня' }));
    expect(await screen.findByText('Бездомный бог')).toBeInTheDocument();
  });

  it('выбор другой вкладки показывает её день', async () => {
    await renderUi(fakeApi(), <ScheduleScreen />);
    await screen.findByText('Бездомный бог');
    const other = screen.getAllByRole('tab').find((t) => t.getAttribute('aria-selected') === 'false')!;
    await userEvent.click(other);
    expect(await screen.findByText('В этот день серий нет')).toBeInTheDocument();
  });
});

describe('блок «Сегодня выходит»', () => {
  it('показывает серии сегодняшнего дня и ссылку на неделю', async () => {
    await renderUi(fakeApi(), <TodaySlab />);
    const slab = await screen.findByRole('region', { name: 'Сегодня выходит' });
    expect(await within(slab).findByText('Бездомный бог')).toBeInTheDocument();
    expect(within(slab).getByRole('link', { name: 'Вся неделя' })).toHaveAttribute('href', '/schedule');
  });

  it('название и обложка в блоке открывают тайтл', async () => {
    await renderUi(fakeApi(), <><TodaySlab /><Where /></>);
    const slab = await screen.findByRole('region', { name: 'Сегодня выходит' });
    await userEvent.click(await within(slab).findByRole('button', { name: 'Бездомный бог' }));
    expect(screen.getByLabelText('адрес')).toHaveTextContent('?title=1');
  });

  it('без серий — сообщение вместо списка', async () => {
    await renderUi(fakeApi({ items: [] }), <TodaySlab />);
    expect(await screen.findByText('Сегодня новых серий из вашего списка нет.')).toBeInTheDocument();
  });
});
