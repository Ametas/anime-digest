import type { components } from '@anime-hub/api/site';
import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { EntryPanel } from './EntryPanel';
import type { Entry } from './model';
import { ReadNext } from './ReadNext';

type Card = components['schemas']['TitleCard'];

const manga = { id: 300, name: 'Фрирен', name_orig: 'Sousou no Frieren', slug: 'frieren', kind: 'manga', year: 2020, release_status: 'ongoing', episodes_aired: 0, sources: [], manga: { chapters_total: null, volumes_total: null } };
const invite = { mascot: 'aya', line: 'Там уже ждёт 81-я глава.', manga_id: 300, next: 81, from_start: false };
const card = (over: object = {}) => ({
  title: { id: 7, name: 'Фрирен 2', adapted_from: [{ title: manga, in_diary: false, coverage: { from: 61, to: 80, volume: 9, next: 81, total: 147, differs: false, url: null } }] },
  invite: { ...invite, ...over },
}) as unknown as Card;
const reading = (known: number | undefined) => ({ title: manga, status: 'watching', progress: 80, progress_volumes: 0, known_chapters: known, rating: null, updated_at: '2026-12-26T00:00:00Z', completed_now: false }) as unknown as Entry;

/** Сервер в миниатюре: ответы на приглашение и что у него просили. */
function server(fail = false) {
  const calls: string[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    const body = req.method === 'POST' ? ((await req.json().catch(() => null)) as { answer?: string } | null) : null;
    calls.push([req.method, path, body?.answer].filter(Boolean).join(' '));
    if (fail) return new Response('{}', { status: 500, headers: { 'content-type': 'application/problem+json' } });
    if (req.method === 'DELETE') return new Response(null, { status: 204 });
    if (path.endsWith('/known-read')) return Response.json(reading(undefined));
    const agreed = body?.answer !== 'later';
    return Response.json({ line: agreed ? 'Быстро же тебя уговорить.' : null, mascot: agreed ? 'aya' : null, entry: agreed ? reading(80) : null });
  });
  return calls;
}

async function show(ui: React.ReactNode) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}><MemoryRouter>{ui}</MemoryRouter></QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('приглашение маскота в мангу', () => {
  it('согласие добавляет мангу, её можно открыть или отменить', async () => {
    const calls = server();
    const open = vi.fn();
    await show(<ReadNext card={card()} onOpen={open} />);
    expect(screen.getByRole('region', { name: 'Читаем дальше?' })).toHaveTextContent('Ая');
    expect(screen.getByText(invite.line)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /Читать с 81/ }));
    expect(await screen.findByRole('region', { name: 'Договорились' })).toHaveTextContent('Быстро же тебя уговорить.');
    expect(screen.getByRole('status')).toHaveTextContent('глава 80');
    await userEvent.click(screen.getByRole('button', { name: 'Открыть' }));
    expect(open).toHaveBeenCalledWith(300);
    await userEvent.click(screen.getByRole('button', { name: 'Отменить' }));
    expect(await screen.findByRole('region', { name: 'Читаем дальше?' })).toBeInTheDocument();
    expect(calls).toEqual(['POST /v1/me/diary/manga-invites/7 continue', 'DELETE /v1/me/diary/entries/300']);
  });

  it('аниме разошлось с мангой: главное — читать с начала, а без главы второй кнопки нет', async () => {
    const calls = server();
    const view = await show(<ReadNext card={card({ from_start: true })} />);
    expect(screen.getByRole('button', { name: /Всё равно с 81/ })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Читать с начала' }));
    expect(calls[0]).toContain('start');
    view.unmount();
    await show(<ReadNext card={card({ from_start: true, next: null })} />);
    expect(screen.getAllByRole('button').map((b) => b.textContent)).toEqual(['Добавить в дневник', 'Не сейчас']);
  });

  it('у манхвы с сезонами кнопка и ответ называют сезон', async () => {
    server();
    const tower = card({ next: 80 });
    const source = tower.title.adapted_from![0]!;
    source.coverage = { ...source.coverage!, to: 79, next: 80, total: 652, in_season: { from: null, to: { season: 1, chapter: 78 }, next: { season: 2, chapter: 0 } } };
    await show(<ReadNext card={tower} />);
    expect(screen.getByText('Глав в аниме: 79 из 652')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Читать: сезон 2 с начала' }));
    expect(await screen.findByRole('status')).toHaveTextContent('Дальше сезон 2 с начала');
  });

  it('сбой виден, приглашение остаётся; без приглашения стоит обычная строка', async () => {
    server(true);
    const view = await show(<ReadNext card={card()} />);
    await userEvent.click(screen.getByRole('button', { name: 'Не сейчас' }));
    expect(await screen.findByRole('alert')).toBeInTheDocument();
    view.unmount();
    await show(<ReadNext card={{ ...card(), invite: undefined }} />);
    expect(screen.getByRole('heading', { name: 'Читать дальше' })).toBeInTheDocument();
  });
});

describe('главы, знакомые по аниме', () => {
  it('в карточке манги их отмечают прочитанными', async () => {
    const calls = server();
    const view = await show(<EntryPanel entry={reading(80)} saving={false} />);
    expect(screen.getByText(/Главы 1–80 знакомы по аниме/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Отметить прочитанными' }));
    await vi.waitFor(() => expect(calls).toContain('POST /v1/me/diary/entries/300/known-read'));
    view.unmount();
    await show(<EntryPanel entry={reading(undefined)} saving={false} />);
    expect(screen.queryByText(/знакомы по аниме/)).toBeNull();
  });
});
