import commonEn from '@anime-hub/i18n/locales/en/common.json';
import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import en from '../../../../locales/en/site.json';
import ru from '../../../../locales/ru/site.json';
import { CommandEntry } from './CommandEntry';
import type { CommandPreview, CommandQuestion, CommandRow } from './model';

interface Call { method: string; path: string; body: { text?: string; lang?: string; edit?: Record<string, unknown>; draft?: { rows: Record<string, unknown>[]; questions: { id: string }[]; focus?: string; last_id?: number } } & Record<string, unknown> }

const row = (over: Partial<CommandRow> = {}): CommandRow => ({
  id: 'r1', action: 'patch', title_id: 101, display_name: 'Фрирен', year: 2023, season: 1, episodes_total: 28, ceiling: 28, intent: { delta: 2 },
  before: { progress: 12, status: 'watching', rating: 8 }, after: { progress: 14, status: 'watching', rating: 8 }, patch: { progress: 14 },
  changed: ['progress'], dates_reset: false, issue: null, included: true, updated_at: 'v1', ...over,
});
const question = (over: Partial<CommandQuestion> = {}): CommandQuestion => ({
  id: 'r2', code: 'choose_season', query: 'Битва', intent: { delta: 1 }, value: null, choices: [], rows: [], more: false,
  options: [{ title_id: 201, display_name: 'Битва', season: 1 }, { title_id: 202, display_name: 'Битва 2', season: 2, in_diary: 'watching', progress: 18, episodes_total: 23 }], ...over,
});
const preview = (over: Partial<CommandPreview> = {}): CommandPreview => ({ rows: [row()], questions: [], unparsed: [], ...over });
const reply = (status: number, body: unknown, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json', ...headers } });

type Answer = CommandPreview | Response | Promise<Response> | (() => Promise<Response>);

/** Окно с ответами разбора по очереди; `access: null` — команды недоступны. */
async function open(answers: Answer[] = [], { access = true, lang = 'ru' as 'ru' | 'en', write = undefined as ((c: Call) => Response) | undefined } = {}) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const call: Call = { method: req.method, path: new URL(req.url).pathname.replace('/api', ''), body: req.method === 'GET' ? {} : await req.clone().json() };
    if (call.path === '/v1/me/diary/commands') return access ? reply(200, { languages: ['ru', 'en'], mascot: 'kai', voice: false, max_chars: 50, max_rows: 5, max_options: 5, requests_per_minute: 30 }) : reply(404, { status: 404, code: 'not_found' });
    calls.push(call);
    if (!call.path.endsWith('preview')) return write?.(call) ?? reply(200, { title: { id: 101 }, progress: call.body.progress, status: 'watching', rating: 8, updated_at: 'v2' });
    const next = answers.shift()!;
    if (typeof next === 'function') return next();
    return next instanceof Response || next instanceof Promise ? next : reply(200, next);
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site: ru }, en: { common: commonEn, site: en } });
  await i18n.changeLanguage(lang);
  const view = render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter><CommandEntry /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  const user = userEvent.setup();
  if (access) {
    await user.click(await screen.findByRole('button', { name: lang === 'ru' ? 'Записать командой' : 'Add with a command' }));
    await screen.findByRole('dialog', {}, { timeout: 5000 });
  }
  const say = async (text: string) => { await user.type(screen.getAllByRole('textbox').at(-1)!, `${text}{Enter}`); };
  const previews = () => calls.filter((c) => c.path.endsWith('preview')).map((c) => c.body);
  const writes = () => calls.filter((c) => !c.path.endsWith('preview') && c.method !== 'GET');
  return { user, say, previews, writes, view };
}
const button = (name: string | RegExp) => screen.findByRole('button', { name });
const background = (hidden: boolean) => act(async () => {
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(hidden);
  document.dispatchEvent(new Event('visibilitychange'));
});

afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); });

describe('окно команд дневника', () => {
  it('без доступа входа нет', async () => {
    await open([], { access: false });
    await new Promise((done) => { setTimeout(done, 20); });
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('пример заполняет поле, Enter разбирает, дневник меняется только по «Записать»', async () => {
    const { user, previews, writes } = await open([preview()]);
    await user.click(await button('«Ещё две серии Фрирен»'));
    expect(previews()).toHaveLength(0);
    await user.keyboard('{Enter}');
    const card = await screen.findByRole('region', { name: 'Фрирен' });
    expect(card).toHaveTextContent('14из 28+2');
    expect(previews()).toEqual([{ lang: 'ru', text: 'Ещё две серии Фрирен' }]);
    expect(writes()).toHaveLength(0);
    await user.dblClick(await button('Записать 1 тайтл'));
    expect(await screen.findByText('Записан 1 тайтл из 1')).toHaveAttribute('role', 'status');
    expect(writes()).toMatchObject([{ method: 'PATCH', body: { progress: 14, expected_updated_at: 'v1' } }]);
  });

  it('вопрос получает фокус и закрывает запись до ответа', async () => {
    const { user, say, previews } = await open([preview({ questions: [question()] }), preview({ rows: [row(), row({ id: 'r2', title_id: 202, display_name: 'Битва 2' })] })]);
    await say('две фразы');
    expect(await button('Записать 1 тайтл')).toBeDisabled();
    expect(await button('Битва')).toHaveFocus();
    await user.click(await button('Битва 2'));
    expect(await button('Записать 2 тайтла')).toBeEnabled();
    expect(previews()[1]).toMatchObject({ edit: { id: 'r2', select: { title_id: 202 } }, draft: { focus: 'r2', last_id: 2, rows: [{ id: 'r1', updated_at: 'v1' }] } });
  });

  it('оценка без тайтла уходит выбранной строке, вопроса в черновике больше нет', async () => {
    const { user, say, previews } = await open([preview({ questions: [question({ code: 'rating_target', options: [], intent: {}, value: 9, rows: ['r1'] })] }), preview()]);
    await say('поставь девять');
    await user.click(await button('Фрирен'));
    await waitFor(() => expect(previews()[1]).toMatchObject({ edit: { id: 'r1', set: { rating: 9 } }, draft: { questions: [] } }));
  });

  it('правка: число проверяется на месте, уходит только изменённое, до «Готово» записать нельзя', async () => {
    const { user, say, previews } = await open([preview(), preview({ rows: [row({ after: { progress: 20, status: 'watching', rating: 8 } })] })]);
    await say('фраза');
    await user.click(await button('Изменить: Фрирен'));
    expect(await button('Записать 1 тайтл')).toBeDisabled();
    const field = screen.getByRole('textbox', { name: 'Серия' });
    await user.clear(field);
    await user.type(field, '29');
    expect(await button('Готово')).toBeDisabled();
    await user.clear(field);
    await user.type(field, '19');
    await user.click(await button('Плюс серия'));
    expect(screen.getByRole('slider')).toHaveAttribute('aria-valuetext', '20 из 28');
    await user.click(await button('Готово'));
    expect(await button('Записать 1 тайтл')).toBeEnabled();
    expect(previews()[1]!.edit).toEqual({ id: 'r1', set: { progress: 20 } });
  });

  it('длинный сериал: один ползунок вместо сотен кнопок, без предела остаются число и шаг', async () => {
    const { user, say } = await open([preview({ rows: [row({ ceiling: 1100, episodes_total: null }), row({ id: 'r2', title_id: 2, display_name: 'Анонс', ceiling: null, episodes_total: null })] })]);
    await say('фраза');
    await user.click(await button('Изменить: Фрирен'));
    expect(screen.getByRole('slider')).toHaveAttribute('max', '1100');
    expect(within(screen.getByRole('region', { name: 'Фрирен' })).getAllByRole('button').length).toBeLessThan(10);
    await user.click(await button('Изменить: Анонс'));
    expect(screen.queryByRole('slider')).toBeNull();
    expect(screen.getByRole('textbox', { name: 'Серия' })).toHaveValue('14');
  });

  it('убрать и вернуть: счётчик меняется, возврат пересчитывает строку', async () => {
    const two = [row(), row({ id: 'r2', title_id: 2, display_name: 'Битва' })];
    const { user, say, previews } = await open([preview({ rows: two }), preview({ rows: two })]);
    await say('фраза');
    await user.click(await button('Не записывать: Битва'));
    expect(await button('Записать 1 тайтл')).toBeEnabled();
    expect(previews()).toHaveLength(1);
    await user.click(await button('Вернуть'));
    expect(await button('Записать 2 тайтла')).toBeEnabled();
    expect(previews()[1]).toMatchObject({ edit: { refresh: true }, draft: { rows: [{ included: true }, { id: 'r2', included: true }] } });
  });

  it('расхождение: до ответа уходит прежняя версия, «Поставить 15» подтверждает новую', async () => {
    const stale = row({ before: { progress: 13, status: 'watching', rating: 8 }, after: { progress: 15, status: 'watching', rating: 8 }, patch: { progress: 15 }, updated_at: 'v2', issue: 'stale_entry' });
    const { user, say, previews, writes } = await open([preview(), preview({ rows: [stale] }), preview({ rows: [stale] })]);
    await say('фраза');
    await button('Записать 1 тайтл');
    await background(true);
    await background(false);
    expect(await screen.findByText('Пока вы говорили, в дневнике стало 13 серий. Поставить 15?')).toBeInTheDocument();
    expect(await button('Записать 0 тайтлов')).toBeDisabled();
    await say('ещё');
    await waitFor(() => expect(previews()[2]!.draft!.rows[0]).toMatchObject({ before: { progress: 12 }, updated_at: 'v1' }));
    await user.click(await button('Поставить 15'));
    await user.click(await button('Записать 1 тайтл'));
    await waitFor(() => expect(writes()).toMatchObject([{ body: { progress: 15, expected_updated_at: 'v2' } }]));
  });

  it('непонятый кусок выделен и блокирует запись, пока его не пропустят', async () => {
    const { user, say } = await open([preview({ unparsed: [{ code: 'unclear', start: 3, end: 6 }] })]);
    await say('😀а бвг');
    expect((await screen.findByText('бвг')).tagName).toBe('MARK');
    expect(await button('Записать 1 тайтл')).toBeDisabled();
    await user.click(await button('Пропустить'));
    expect(await button('Записать 1 тайтл')).toBeEnabled();
  });

  it('карандаш разбирает исправленную фразу от черновика до неё', async () => {
    const { user, say, previews } = await open([preview(), preview({ rows: [row(), row({ id: 'r2', display_name: 'Битва' })] }), preview()]);
    await say('первая');
    await button('Записать 1 тайтл');
    await say('вторая');
    await button('Записать 2 тайтла');
    await user.click(await button('Исправить фразу'));
    expect(await button('Записать 2 тайтла')).toBeDisabled();
    await user.type(screen.getByDisplayValue('вторая'), ' иначе{Enter}');
    await button('Записать 1 тайтл');
    expect(previews()[2]).toMatchObject({ text: 'вторая иначе', draft: { rows: [{ id: 'r1' }], last_id: 2 } });
  });

  it.each([
    [reply(429, { status: 429, code: 'rate_limited' }, { 'retry-after': '7' }), 'Слишком много запросов. Повторите через 7 с.'],
    [reply(404, { status: 404, code: 'not_found' }), 'Команды сейчас недоступны. Готовые карточки записать можно.'],
    [() => Promise.reject<Response>(new TypeError('offline')), 'Нет ответа от Neksa. Проверьте подключение и повторите.'],
  ])('сбой разбора оставляет черновик и набранный текст', async (failure, message) => {
    const { say } = await open([preview(), failure]);
    await say('фраза');
    await button('Записать 1 тайтл');
    await say('ещё одна');
    expect(await screen.findByRole('alert')).toHaveTextContent(message);
    expect(screen.getByDisplayValue('ещё одна')).toBeInTheDocument();
    expect(await button('Записать 1 тайтл')).toBeEnabled();
  });

  it('фон прерывает разбор, сам он не повторяется, поздний ответ не принимается', async () => {
    let finish: (response: Response) => void = () => {};
    const { say, previews } = await open([new Promise((resolve) => { finish = resolve; })]);
    await say('фраза');
    await background(true);
    finish(reply(200, preview()));
    await background(false);
    expect(await screen.findByRole('alert')).toHaveTextContent('Разбор прервался');
    expect(screen.queryByRole('region', { name: 'Фрирен' })).toBeNull();
    expect(previews()).toHaveLength(1);
  });

  it('закрытие стирает разговор: новое окно пустое, поздний ответ прошлого не виден', async () => {
    let finish: (response: Response) => void = () => {};
    const { user, say } = await open([new Promise((resolve) => { finish = resolve; })]);
    await say('фраза');
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    await user.click(await button('Записать командой'));
    finish(reply(200, preview()));
    expect(await screen.findByText('Напишите, что изменить в дневнике')).toBeInTheDocument();
    expect(screen.getByRole('textbox')).toHaveValue('');
    await new Promise((done) => { setTimeout(done, 20); });
    expect(screen.queryByRole('region', { name: 'Фрирен' })).toBeNull();
  });

  it('пока строка не решена, новую команду не начать; «Исправить» возвращает её в черновик', async () => {
    const { user, say } = await open([preview(), preview()], { write: () => reply(400, { status: 400, code: 'invalid_payload' }) });
    await say('фраза');
    await user.click(await button('Записать 1 тайтл'));
    expect(await screen.findByText('Проверьте значения.')).toBeInTheDocument();
    expect(screen.getByRole('textbox')).toBeDisabled();
    await user.click(await button('Исправить'));
    expect(await screen.findByRole('region', { name: 'Фрирен' })).toBeInTheDocument();
    expect(await button('Готово')).toBeInTheDocument();
  });

  it('следующая команда не трогает записанные строки и получает новые номера', async () => {
    const { user, say, previews } = await open([preview(), preview({ rows: [row({ id: 'r2', display_name: 'Битва' })] })]);
    await say('фраза');
    await user.click(await button('Записать 1 тайтл'));
    await screen.findByText('Записан 1 тайтл из 1');
    await say('вторая');
    await screen.findByRole('region', { name: 'Битва' });
    expect(previews()[1]).toEqual({ lang: 'ru', text: 'вторая', draft: { last_id: 1 } });
    expect(screen.queryByText('Фрирен')).toBeNull();
  });

  it('английский интерфейс: язык команд, подписи и склонения', async () => {
    const { user, say, previews } = await open([preview({ rows: [row(), row({ id: 'r2', display_name: 'B', issue: 'progress_above_ceiling', after: null, patch: null, ceiling: 7 })] })], { lang: 'en' });
    await say('Two more');
    expect(await button('Save 1 title')).toBeDisabled();
    expect(screen.getByRole('alert')).toHaveTextContent('Only 7 episodes can be marked so far.');
    expect(previews()[0]!.lang).toBe('en');
    await user.click(await button('Do not save: B'));
    expect(await button('Save 1 title')).toBeEnabled();
  });
});
