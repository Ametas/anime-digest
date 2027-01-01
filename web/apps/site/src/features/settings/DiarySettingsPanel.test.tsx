import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { DiarySettingsPanel } from './DiarySettingsPanel';

function stub(sources: object[] = [{ code: 'shikimori', name: 'Shikimori' }, { code: 'annict', name: 'Annict' }]) {
  const puts: unknown[] = [];
  let settings: Record<string, unknown> = { list_public: true, notify_new_episodes: false, group_franchises: true, main_story_only: false, preferred_source: null, updated_at: '2026-01-01T00:00:00Z' };
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const req = input as Request;
    const path = new URL(req.url).pathname.replace('/api', '');
    const ok = (b: unknown) => new Response(JSON.stringify(b), { status: 200, headers: { 'content-type': 'application/json' } });
    if (path === '/v1/catalog/sources') return ok({ default_source: 'shikimori', sources });
    if (req.method === 'PUT') { const body = await req.json(); puts.push(body); settings = { ...settings, ...body }; return ok(settings); }
    return ok(settings);
  });
  return puts;
}

async function renderPanel() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><DiarySettingsPanel /></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

afterEach(() => vi.unstubAllGlobals());

describe('настройки дневника', () => {
  it('показывает значения из API', async () => {
    stub();
    await renderPanel();
    expect(await screen.findByRole('switch', { name: 'По франшизам' })).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('switch', { name: 'Только основная история' })).toHaveAttribute('aria-checked', 'false');
  });

  it('переключатель шлёт целое тело без служебных полей: обязательные флаги остаются как были', async () => {
    const puts = stub();
    await renderPanel();
    await userEvent.click(await screen.findByRole('switch', { name: 'Только основная история' }));
    await vi.waitFor(() => expect(puts).toEqual([{ list_public: true, notify_new_episodes: false, main_story_only: true }]));
  });

  it('предпочтительный источник выбирается из допущенных, «по общему приоритету» сбрасывает его пустой строкой', async () => {
    const puts = stub();
    await renderPanel();
    await userEvent.click(await screen.findByRole('combobox', { name: 'Откуда брать названия и постеры' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Annict' }));
    await vi.waitFor(() => expect(puts.at(-1)).toMatchObject({ preferred_source: 'annict' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Откуда брать названия и постеры' }));
    await userEvent.click(await screen.findByRole('option', { name: 'По общему приоритету' }));
    await vi.waitFor(() => expect(puts.at(-1)).toMatchObject({ preferred_source: '' }));
  });

  it('без допущенных источников выбора источника нет', async () => {
    stub([]);
    await renderPanel();
    await screen.findByRole('switch', { name: 'По франшизам' });
    expect(screen.queryByRole('combobox')).toBeNull();
  });
});
