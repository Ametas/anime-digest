import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { ImportPanel } from './ImportPanel';

const ID = '7d9f2f2e-0000-4000-8000-000000000001';
const job = (extra: object = {}) => ({
  id: ID, source: 'shikimori', media: 'manga', username: 'reader', status: 'queued', total: 0, processed: 0, added: 0, skipped: 0, skipped_adult: 0, not_found: 0, over_limit: 0,
  created_at: '2026-12-25T00:00:00Z', ...extra,
});
const source = (code: string, name: string, manga: boolean) => ({ code, name, manga, capabilities: { user_lists: code !== 'annict' } });

interface Opts { active?: object; steps?: object[]; pro?: boolean; startStatus?: number; startCode?: string }

function fakeApi({ active, steps = [], pro = true, startStatus, startCode }: Opts = {}) {
  const calls: { key: string; body: unknown }[] = [];
  let step = 0;
  const fetchImpl = async (input: RequestInfo | URL) => {
    const req = input as Request;
    const url = new URL(req.url);
    const key = `${req.method} ${url.pathname.replace('/api', '')}`;
    calls.push({ key, body: req.method === 'POST' ? await req.clone().text() : null });
    const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status, headers: { 'content-type': status < 400 ? 'application/json' : 'application/problem+json' } });
    switch (key) {
      case 'GET /v1/catalog/sources': return json({ manga: true, default_source: 'shikimori', sources: [source('shikimori', 'Shikimori', true), source('kitsu', 'Kitsu', false), source('annict', 'Annict', false)] });
      case 'GET /v1/me/entitlements': return json({ plan: { code: pro ? 'pro' : 'free', name: 'x' }, features: [{ key: 'diary.import', kind: 'flag', enabled: pro, period: 'none' }] });
      case 'GET /v1/me/diary/imports/active': return json({ job: active ?? null });
      case 'POST /v1/me/diary/imports':
      case 'POST /v1/me/diary/imports/file':
        return startStatus ? json({ type: 'x', title: 'x', status: startStatus, code: startCode, detail: 'x' }, startStatus) : json(job(), 202);
      case `GET /v1/me/diary/imports/${ID}`: return json(steps[Math.min(step++, steps.length - 1)] ?? job());
      default: return json({}, 404);
    }
  };
  return { calls, fetchImpl, of: (key: string) => calls.filter((c) => c.key === key) };
}

async function show(api: ReturnType<typeof fakeApi>, at = '/diary?media=manga&import=1') {
  vi.stubGlobal('fetch', api.fetchImpl);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter initialEntries={[at]}><ImportPanel /></MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('перенос списка', () => {
  it('переносит мангу по нику и показывает итог, а потом снова даёт форму', async () => {
    const done = job({ status: 'done', total: 5, processed: 5, added: 3, skipped: 1, skipped_adult: 1, over_limit: 2 });
    const api = fakeApi({ steps: [done] });
    await show(api);
    // мангу умеет отдавать только Shikimori: выбирать не из чего
    const nick = await screen.findByRole('textbox', { name: 'Ваш ник на Shikimori' });
    expect(screen.queryByText('Откуда')).not.toBeInTheDocument();
    expect(screen.getByText(/главы, тома/)).toBeInTheDocument();
    await userEvent.type(nick, ' reader {Enter}');
    expect(JSON.parse(api.of('POST /v1/me/diary/imports')[0]!.body as string)).toEqual({ source: 'shikimori', username: 'reader', media: 'manga' });
    expect(await screen.findByRole('heading', { name: 'Манга перенесена' }, { timeout: 4000 })).toBeInTheDocument();
    expect(screen.getByText(/Не поместились 2 записи/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Открыть дневник' })).toHaveAttribute('href', '/diary?media=manga');
    await userEvent.click(screen.getByRole('button', { name: 'Перенести ещё' }));
    expect(screen.getByRole('textbox', { name: 'Ваш ник на Shikimori' })).toBeInTheDocument();
  });

  it('для аниме предлагает все сервисы со списками', async () => {
    await show(fakeApi(), '/diary?import=1');
    await userEvent.click(await screen.findByRole('combobox', { name: 'Откуда' }));
    expect(screen.getAllByRole('option').map((o) => o.textContent)).toEqual(['Shikimori', 'Kitsu']);
  });

  it('файл уходит как есть, а нечитаемый объясняется словами', async () => {
    const api = fakeApi({ steps: [job({ source: 'file', username: 'mangas.xml', status: 'failed', error: 'file_not_mal_xml' })] });
    await show(api);
    await userEvent.upload(await screen.findByLabelText('Выбрать файл'), new File(['<myanimelist/>'], 'mangas.xml', { type: 'text/xml' }));
    expect(api.of('POST /v1/me/diary/imports/file')[0]?.body).toBe('<myanimelist/>');
    expect(await screen.findByRole('alert', undefined, { timeout: 4000 })).toHaveTextContent('Не удалось прочитать файл');
    expect(screen.getByRole('button', { name: 'Попробовать ещё раз' })).toBeInTheDocument();
  });

  it('идущий импорт виден сразу, даже если его запустили в боте', async () => {
    const running = job({ status: 'running', total: 340, processed: 120, added: 100 });
    await show(fakeApi({ active: running, steps: [running] }));
    expect(await screen.findByRole('heading', { name: 'Переносим мангу' })).toBeInTheDocument();
    expect(screen.getByText(/Готово 120 из 340/)).toBeInTheDocument();
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
  });

  it('на тарифе без импорта вместо формы — объяснение', async () => {
    await show(fakeApi({ pro: false }));
    expect(await screen.findByText('Перенос списка есть на тарифе Pro.')).toBeInTheDocument();
    expect(screen.queryByRole('textbox')).not.toBeInTheDocument();
  });

  it('негодный ник объясняется рядом с формой', async () => {
    await show(fakeApi({ startStatus: 400, startCode: 'invalid_payload' }));
    await userEvent.type(await screen.findByRole('textbox', { name: 'Ваш ник на Shikimori' }), 'a/b{Enter}');
    expect(await screen.findByRole('alert')).toHaveTextContent('Не похоже на ник');
  });
});
