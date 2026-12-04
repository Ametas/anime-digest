import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { LoginForm } from './LoginForm';

async function renderForm(search: string, fetchImpl: typeof fetch) {
  vi.stubGlobal('fetch', fetchImpl);
  window.history.replaceState(null, '', `/login.html${search}`);
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient()}>
        <LoginForm />
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

const widgetResponse = () =>
  Promise.resolve(new Response(JSON.stringify({ bot_username: 'hub_bot', state: 's1' }), { status: 200, headers: { 'content-type': 'application/json' } }));

afterEach(() => vi.unstubAllGlobals());

describe('LoginForm', () => {
  it('показывает виджет с именем бота из API', async () => {
    const { container } = await renderForm('', widgetResponse);
    await vi.waitFor(() => expect(container.querySelector('script')?.dataset.telegramLogin, container.innerHTML).toBe('hub_bot'));
  });

  it('показывает причину из ?error= доступным сообщением', async () => {
    await renderForm('?error=expired', widgetResponse);
    expect((await screen.findAllByRole('alert'))[0]?.textContent).toBe(site.login.error.expired);
  });

  it('если API не отдал настройки — сообщение, а не пустая страница', async () => {
    await renderForm('', () => Promise.resolve(new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } })));
    expect(await screen.findByText(site.login.unavailable)).toBeTruthy();
  });
});
