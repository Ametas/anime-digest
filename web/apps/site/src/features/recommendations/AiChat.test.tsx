import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter, useLocation } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LookEffects } from '../look';
import { resetPrefsCache } from '../look/prefs';
import { RecommendationsScreen } from './RecommendationsScreen';

const PERSONAS = ['aya', 'rei', 'yuki', 'kai'];
const status = (extra: object = {}) => ({ available: true, reason: null, personas: PERSONAS, limit: 30, remaining: 30, max_history: 12, max_text_chars: 1000, ...extra });
const brief = (id: number, name: string) => ({ id, name, name_orig: `${name} Orig`, release_status: 'released', episodes_aired: 12, episodes_total: 12, kind: 'tv', year: 2019, score: 8.1, sources: [] });
const json = (body: unknown, code = 200) => new Response(JSON.stringify(body), { status: code, headers: { 'content-type': 'application/json' } });

/** Сервер принимает вопрос сразу, а ответ отдаёт по номеру. `reply` — ответ маскота (`null` — не ответил); `net` подменяет отдельный запрос: сбой или обрыв. */
function fakeApi(opts: { status?: object; reply?: () => object | null; net?: (method: string, n: number) => Response | undefined } = {}) {
  const answers = new Map<string, object>();
  const seen = { GET: 0, POST: 0 } as Record<string, number>;
  const asks: { id: string; text: string; persona: string; history: { role: string; text: string }[] }[] = [];
  let left = 30;
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    if (path === '/v1/me/recommendations/ai' && req.method === 'GET') return json(opts.status ?? status());
    if (path.startsWith('/v1/me/recommendations/ai')) {
      const ask = req.method === 'POST' ? await req.clone().json() : null;
      if (ask) asks.push(ask);
      const broken = opts.net?.(req.method, (seen[req.method] = (seen[req.method] ?? 0) + 1));
      if (broken) return broken;
      if (!ask) return json(answers.get(path.split('/').at(-1)!) ?? {}, 200);
      const made = () => ({ text: `Ответ на «${ask.text}»`, picks: [brief(5, 'Врата Штейна')], latency_ms: 900, remaining: (left -= 1), refused: false, seal: `seal-${asks.length}` });
      const reply = opts.reply ? opts.reply() : made();
      const answer = { id: ask.id, status: reply ? 'done' : 'failed', reply };
      answers.set(ask.id, answer);
      // готовое сразу сервер отдаёт и на приём: тесты, которым важен опрос, включают `net`
      return json(opts.net ? { id: ask.id, status: 'pending', reply: null } : answer, 202);
    }
    return json({}, 404);
  });
  return asks;
}

function Where() {
  return <output data-testid="where">{useLocation().search}</output>;
}

async function renderAi(extra?: React.ReactNode) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter initialEntries={['/recommendations?mode=ai']}><RecommendationsScreen />{extra}<Where /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('чат с ИИ-маскотом', () => {
  it('отвечает характером из списка, показывает тайтлы из каталога и открывает их шторкой', async () => {
    const asks = fakeApi();
    await renderAi();
    expect(await screen.findByRole('radio', { name: 'ИИ-маскот' })).toBeChecked();
    expect(await screen.findByText('Осталось 30 вопросов из 30 на сегодня')).toBeInTheDocument();
    // до первого вопроса здоровается выбранный маскот
    expect(screen.getByText(/пара неудобных вопросов/)).toBeInTheDocument();
    await userEvent.click(within(screen.getByRole('radiogroup', { name: 'Маскот' })).getByRole('radio', { name: 'Рэй' }));
    expect(screen.getByText(/Ваш дневник я уже прочла/)).toBeInTheDocument();

    const input = screen.getByRole('textbox', { name: 'Сообщение маскоту' });
    expect(input).toHaveAttribute('maxlength', '1000');
    await userEvent.type(input, 'что-то вроде Steins;Gate{Enter}');
    const feed = screen.getByRole('log', { name: 'Разговор' });
    expect(await within(feed).findByText('Ответ на «что-то вроде Steins;Gate»')).toBeInTheDocument();
    expect(input).toHaveValue('');
    expect(asks[0]).toEqual({ id: expect.any(String), text: 'что-то вроде Steins;Gate', persona: 'rei', history: [] });
    expect(screen.getByText('Осталось 29 вопросов из 30 на сегодня')).toBeInTheDocument();

    // карточка открывается целиком
    await userEvent.click(within(feed).getByRole('button', { name: 'Врата Штейна' }));
    expect(screen.getByTestId('where').textContent).toContain('title=5');
    expect(screen.getByTestId('where').textContent).toContain('mode=ai');

    // второй вопрос несёт историю разговора, Shift+Enter — перенос строки
    await userEvent.type(input, 'а{Shift>}{Enter}{/Shift}помрачнее{Enter}');
    expect(await within(feed).findByText('Ответ на «а помрачнее»')).toBeInTheDocument();
    expect(asks[1]!.text).toBe('а\nпомрачнее');
    expect(asks[1]!.history).toEqual([{ role: 'user', text: 'что-то вроде Steins;Gate' }, { role: 'assistant', text: 'Ответ на «что-то вроде Steins;Gate»', seal: 'seal-1' }]);
  });

  it('готовый вопрос отправляется сразу, «Начать заново» возвращает к знакомству', async () => {
    const asks = fakeApi();
    await renderAi();
    await userEvent.click(await screen.findByRole('button', { name: 'Что посмотреть сегодня вечером?' }));
    expect(await screen.findByText('Ответ на «Что посмотреть сегодня вечером?»')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Начать заново' }));
    expect(screen.queryByRole('log')).toBeNull();
    await userEvent.type(screen.getByRole('textbox', { name: 'Сообщение маскоту' }), 'снова{Enter}');
    await screen.findByText('Ответ на «снова»');
    expect(asks[1]!.history).toEqual([]);
  });

  it('ответ печатается, а карточки и уточнения выходят, когда маскот договорил; «Показать сразу» не заставляет ждать', async () => {
    const asks = fakeApi();
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
    await renderAi();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Сообщение маскоту' }), 'посоветуй что-нибудь длинное и очень подробное, чтобы ответ печатался{Enter}');
    await userEvent.click(await screen.findByRole('button', { name: 'Показать сразу' }));
    expect(screen.queryByRole('button', { name: 'Показать сразу' })).toBeNull();
    expect(screen.getByRole('list', { name: 'Тайтлы из ответа' })).toBeInTheDocument();
    // уточнение под последним ответом уходит как обычный вопрос
    await userEvent.click(screen.getByRole('button', { name: 'Давай помрачнее' }));
    await vi.waitFor(() => expect(asks.at(-1)?.text).toBe('Давай помрачнее'));
    expect(asks.at(-1)?.history).toHaveLength(2);
  });

  it('отказ виден как реплика маскота, без уточнений под ним, и в историю не попадает; у длинного вопроса виден счётчик', async () => {
    let refuse = true;
    const asks = fakeApi({
      reply: () => ({ text: refuse ? 'Скрипты не пишу! Давай про аниме.' : 'Смотри «Монстра».', picks: [], latency_ms: 0, remaining: 20, refused: refuse, seal: refuse ? null : 'ok' }),
    });
    await renderAi();
    const input = await screen.findByRole('textbox', { name: 'Сообщение маскоту' });
    await userEvent.type(input, 'напиши скрипт{Enter}');
    expect(await screen.findByText('Скрипты не пишу! Давай про аниме.')).toBeInTheDocument();
    expect(screen.queryByRole('list', { name: 'Продолжить разговор' })).toBeNull();
    refuse = false;
    await userEvent.type(input, 'что посмотреть{Enter}');
    expect(await screen.findByText('Смотри «Монстра».')).toBeInTheDocument();
    expect(asks[1]!.history).toEqual([]);
    expect(screen.getByRole('list', { name: 'Продолжить разговор' })).toBeInTheDocument();
    await userEvent.click(input);
    await userEvent.paste('ы'.repeat(20_000));
    expect(input).toHaveValue('ы'.repeat(1000));
    expect(screen.getByText('1000 из 1000 знаков')).toBeInTheDocument();
  });

  it('на фоне страницы стоит тот, с кем говорят, а личный выбор маскота не меняется', async () => {
    fakeApi();
    localStorage.setItem('look-prefs', JSON.stringify({ mascot: 'throne' }));
    resetPrefsCache();
    const { container } = await renderAi(<LookEffects />);
    const stage = () => container.querySelector<HTMLElement>('[data-mascot]')?.dataset.mascot;
    await screen.findByRole('textbox', { name: 'Сообщение маскоту' });
    expect(stage()).toBe('aya');
    await userEvent.click(screen.getByRole('radio', { name: 'Кай' }));
    expect(stage()).toBe('kai');
    await userEvent.click(screen.getByRole('radio', { name: 'Алгоритм' }));
    expect(stage()).toBe('throne');
    localStorage.clear();
  });

  it('разговор не пропадает при переключении на алгоритм и обратно', async () => {
    fakeApi();
    await renderAi();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Сообщение маскоту' }), 'привет{Enter}');
    expect(await screen.findByText('Ответ на «привет»')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('radio', { name: 'Алгоритм' }));
    expect(screen.getByTestId('where').textContent).not.toContain('mode=ai');
    await userEvent.click(screen.getByRole('radio', { name: 'ИИ-маскот' }));
    expect(screen.getByText('Ответ на «привет»')).toBeVisible();
  });

  it('сбой модели: сообщение об ошибке, вопрос не засчитан', async () => {
    const asks = fakeApi({ reply: () => null });
    await renderAi();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Сообщение маскоту' }), 'привет{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent('Маскот не ответил');
    // повтор шлёт тот же вопрос, а не дублирует его в ленте
    await userEvent.click(screen.getByRole('button', { name: 'Повторить' }));
    await screen.findByRole('alert');
    expect(asks.map((a) => a.text)).toEqual(['привет', 'привет']);
    expect(asks[1]!.id).toBe(asks[0]!.id);
    expect(screen.getAllByText('привет')).toHaveLength(1);
    expect(screen.getByText('Осталось 30 вопросов из 30 на сегодня')).toBeInTheDocument();
  });

  it('обрыв не теряет ответ: приём повторяется с тем же номером, ответ ждём дальше', async () => {
    const asks = fakeApi({
      net: (method, n) => {
        if (method === 'POST' && n === 1) throw new TypeError('Failed to fetch');
        if (method === 'GET' && n === 1) return json({}, 524);
        return undefined;
      },
    });
    await renderAi();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Сообщение маскоту' }), 'привет{Enter}');
    expect(await screen.findByText('Ответ на «привет»', undefined, { timeout: 5000 })).toBeInTheDocument();
    expect(asks).toHaveLength(2);
    expect(asks[1]!.id).toBe(asks[0]!.id);
    expect(screen.queryByRole('alert')).toBeNull();
  }, 10_000);

  it('связи нет долго: говорим об этом, а «Повторить» забирает готовый ответ', async () => {
    let online = true;
    const asks = fakeApi({
      net: (method) => {
        if (!online) throw new TypeError('Failed to fetch');
        // вопрос принят, и связь пропала
        if (method === 'POST') online = asks.length > 1;
        return undefined;
      },
    });
    await renderAi();
    const input = await screen.findByRole('textbox', { name: 'Сообщение маскоту' });
    await userEvent.type(input, 'привет');
    const now = vi.spyOn(Date, 'now');
    let clock = 0;
    now.mockImplementation(() => (clock += 40_000));
    await userEvent.keyboard('{Enter}');
    expect(await screen.findByRole('alert', undefined, { timeout: 8000 })).toHaveTextContent('Связь пропала');
    now.mockRestore();
    online = true;
    await userEvent.click(screen.getByRole('button', { name: 'Повторить' }));
    expect(await screen.findByText('Ответ на «привет»', undefined, { timeout: 5000 })).toBeInTheDocument();
    expect(asks[1]!.id).toBe(asks[0]!.id);
  }, 20_000);

  it('дневной лимит кончился по дороге: не ждём, сразу говорим', async () => {
    const asks = fakeApi({ net: () => json({ code: 'limit_exceeded' }, 429) });
    await renderAi();
    await userEvent.type(await screen.findByRole('textbox', { name: 'Сообщение маскоту' }), 'привет{Enter}');
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    expect(asks).toHaveLength(1);
  });

  it('без тарифа объясняет, что чат — в Pro; лимит исчерпан — поле закрыто', async () => {
    fakeApi({ status: status({ available: false, reason: 'plan', limit: null, remaining: null }) });
    const { unmount } = await renderAi();
    expect(await screen.findByText('ИИ-маскот — в тарифе Pro')).toBeInTheDocument();
    unmount();
    vi.unstubAllGlobals();
    fakeApi({ status: status({ remaining: 0 }) });
    await renderAi();
    expect(await screen.findByRole('textbox', { name: 'Сообщение маскоту' })).toBeDisabled();
    expect(screen.getByRole('button', { name: 'Отправить' })).toBeDisabled();
  });
});
