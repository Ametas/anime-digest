import { commonResources, createI18n } from '@anime-hub/i18n';
import { render, screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import login from '../../locales/ru/login.json';
import { LoginPage } from './LoginPage';

afterEach(() => { vi.unstubAllGlobals(); window.history.replaceState(null, '', '/'); });

function widget(ok: boolean) {
  const calls: string[] = [];
  vi.stubGlobal('fetch', async (url: string) => {
    calls.push(url);
    return ok
      ? new Response(JSON.stringify({ bot_username: 'moderation_bot', state: 'tok 1' }), { status: 200, headers: { 'content-type': 'application/json' } })
      : new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
  });
  return calls;
}

async function renderPage() {
  const i18n = await createI18n({ ru: { ...commonResources.ru, login } });
  return render(<LoginPage i18n={i18n} />);
}

describe('страница входа администратора', () => {
  it('берёт настройки у API админки и вставляет виджет бота модерации с адресом возврата в админку', async () => {
    const calls = widget(true);
    const { container } = await renderPage();
    expect(screen.getByRole('heading', { level: 1, name: 'Админка' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 3, name: 'Вход администратора' })).toBeInTheDocument();
    await vi.waitFor(() => expect(container.querySelector('script')).not.toBeNull());
    const script = container.querySelector('script')!;
    expect(script.dataset.telegramLogin).toBe('moderation_bot');
    expect(script.dataset.authUrl).toBe('/api/v1/auth/admin/callback?state=tok%201');
    expect(calls).toEqual(['/api/v1/auth/admin/widget']);
  });

  it('вход не настроен или недоступен — сообщение, а не пустая страница', async () => {
    widget(false);
    await renderPage();
    expect(await screen.findByText('Вход сейчас недоступен. Попробуйте позже.')).toBeInTheDocument();
  });

  it('код ошибки из адреса показывается текстом, незнакомый сводится к общему', async () => {
    widget(true);
    window.history.replaceState(null, '', '/login/?error=expired');
    await renderPage();
    expect(await screen.findByText('Подтверждение устарело. Нажмите кнопку ещё раз.')).toBeInTheDocument();
  });
});
