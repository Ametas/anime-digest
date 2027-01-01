import commonEn from '@anime-hub/i18n/locales/en/common.json';
import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { vi } from 'vitest';
import en from '../../../../locales/en/site.json';
import ru from '../../../../locales/ru/site.json';
import { PROFILE_KEY } from '../../session';
import { CommandEntry } from './CommandEntry';
import type { CommandPreview, CommandQuestion, CommandRow } from './model';

export interface Call { method: string; path: string; body: { text?: string; lang?: string; edit?: Record<string, unknown>; draft?: { rows: Record<string, unknown>[]; questions: { id: string }[]; focus?: string; last_id?: number } } & Record<string, unknown> }

export const row = (over: Partial<CommandRow> = {}): CommandRow => ({
  id: 'r1', action: 'patch', title_id: 101, display_name: 'Фрирен', year: 2023, season: 1, episodes_total: 28, ceiling: 28, intent: { delta: 2 },
  before: { progress: 12, status: 'watching', rating: 8 }, after: { progress: 14, status: 'watching', rating: 8 }, patch: { progress: 14 },
  changed: ['progress'], dates_reset: false, issue: null, included: true, updated_at: 'v1', ...over,
});
export const question = (over: Partial<CommandQuestion> = {}): CommandQuestion => ({
  id: 'r2', code: 'choose_season', query: 'Битва', intent: { delta: 1 }, value: null, choices: [], rows: [], more: false,
  options: [{ title_id: 201, display_name: 'Битва', season: 1 }, { title_id: 202, display_name: 'Битва 2', season: 2, in_diary: 'watching', progress: 18, episodes_total: 23 }], ...over,
});
export const preview = (over: Partial<CommandPreview> = {}): CommandPreview => ({ rows: [row()], questions: [], unparsed: [], ...over });
export const reply = (status: number, body: unknown, headers: Record<string, string> = {}) =>
  new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json', ...headers } });

type Answer = CommandPreview | Response | Promise<Response> | (() => Promise<Response>);

/** Окно с ответами разбора по очереди; `access: null` — команды недоступны. */
export async function open(answers: Answer[] = [], { access = true, lang = 'ru' as 'ru' | 'en', write = undefined as ((c: Call) => Response) | undefined, hear = undefined as (() => Response | Promise<Response>) | undefined, deviceAllowed = false } = {}) {
  const calls: Call[] = [];
  const heard: string[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname;
    if (path.endsWith('/v1/me/speech')) {
      if (req.method === 'GET') return hear ? reply(200, { languages: ['ru', 'en', 'uk'], max_seconds: 30, sample_rate_hz: 16000, requests_per_minute: 10 }) : reply(404, { status: 404, code: 'not_found' });
      heard.push(new URL(req.url).search);
      return hear!();
    }
    const call: Call = { method: req.method, path: path.replace('/api', ''), body: req.method === 'GET' ? {} : await req.clone().json() };
    if (call.path === '/v1/me/diary/commands') return access ? reply(200, { languages: ['ru', 'en'], mascot: 'kai', voice: hear != null || deviceAllowed, max_chars: 50, max_rows: 5, max_options: 5, requests_per_minute: 30 }) : reply(404, { status: 404, code: 'not_found' });
    calls.push(call);
    if (!call.path.endsWith('preview')) return write?.(call) ?? reply(200, { title: { id: 101 }, progress: call.body.progress, status: 'watching', rating: 8, updated_at: 'v2' });
    const next = answers.shift()!;
    if (typeof next === 'function') return next();
    return next instanceof Response || next instanceof Promise ? next : reply(200, next);
  });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site: ru }, en: { common: commonEn, site: en } });
  await i18n.changeLanguage(lang);
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  client.setQueryData(PROFILE_KEY, { features: { speech_device: deviceAllowed } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={client}>
        <UiProvider><MemoryRouter><CommandEntry /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
  const user = userEvent.setup();
  if (access) {
    await user.click(await screen.findByRole('button', { name: lang === 'en' ? 'Add with a command' : hear || deviceAllowed ? 'Сказать голосом' : 'Записать командой' }));
    await screen.findByRole('dialog', {}, { timeout: 5000 });
  }
  const say = async (text: string) => { await user.type(screen.getAllByRole('textbox').at(-1)!, `${text}{Enter}`); };
  const previews = () => calls.filter((c) => c.path.endsWith('preview')).map((c) => c.body);
  const writes = () => calls.filter((c) => !c.path.endsWith('preview') && c.method !== 'GET');
  return { user, say, previews, writes, heard };
}
export const button = (name: string | RegExp) => screen.findByRole('button', { name });
export const background = (hidden: boolean) => act(async () => {
  vi.spyOn(document, 'hidden', 'get').mockReturnValue(hidden);
  document.dispatchEvent(new Event('visibilitychange'));
});
