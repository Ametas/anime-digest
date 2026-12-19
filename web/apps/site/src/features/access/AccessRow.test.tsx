import { commonResources, createI18n } from '@anime-hub/i18n';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { afterEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { AccessRow } from './AccessRow';

interface Call { method: string; path: string; body: unknown; headers: Headers }

const reply = (status: number, body?: unknown) =>
  status === 204 ? new Response(null, { status }) : new Response(JSON.stringify(body ?? {}), { status, headers: { 'content-type': status < 300 ? 'application/json' : 'application/problem+json' } });

const b64 = (...bytes: number[]) => btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const buf = (...bytes: number[]) => new Uint8Array(bytes).buffer;

async function renderRow(answer: (c: Call) => Response) {
  const calls: Call[] = [];
  vi.stubGlobal('fetch', async (input: RequestInfo | URL, init?: RequestInit) => {
    const req = input instanceof Request ? input : new Request(input, init);
    const text = await req.clone().text();
    const call: Call = { method: req.method, path: new URL(req.url).pathname.replace('/api', ''), body: text ? JSON.parse(text) : undefined, headers: req.headers };
    calls.push(call);
    return answer(call);
  });
  const assign = vi.fn();
  vi.stubGlobal('location', { ...window.location, assign });
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <AccessRow />
      </QueryClientProvider>
    </I18nextProvider>,
  );
  return { calls, assign };
}

const status = (passkeys: number, elevated = false) => (c: Call) => (c.path === '/v1/auth/access/status' ? reply(200, { passkeys, elevated }) : reply(204));

afterEach(() => vi.unstubAllGlobals());

describe('AccessRow', () => {
  it('не администратору (404) строки нет вовсе', async () => {
    const { calls } = await renderRow(() => reply(404, { code: 'not_found', title: 'x' }));
    await vi.waitFor(() => expect(calls.length).toBe(1));
    expect(screen.queryByRole('button')).toBeNull();
  });

  it('без ключей: подтверждение сессии сайта, затем переход в админку', async () => {
    const { calls, assign } = await renderRow(status(0));
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.confirm }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/admin/'));
    const session = calls.find((c) => c.path === '/v1/auth/access/session')!;
    expect(session.method).toBe('POST');
    expect(session.headers.get('x-requested-with')).toBe('anime-hub');
  });

  it('сайт ждёт «Подтвердить» в боте хаба: ссылка на бота, затем повтор с кодом и переход в админку', async () => {
    const id = 'abcdefghijklmnopqrstuvwx';
    let decision = 'pending';
    const { calls, assign } = await renderRow((c) => {
      if (c.path === '/v1/auth/access/status') return reply(200, { passkeys: 0, elevated: false });
      if (c.path === '/v1/auth/access/session') {
        return c.headers.get('x-confirmation') === id
          ? reply(204)
          : reply(428, { code: 'confirmation_required', title: 'Confirmation required', extra: { id, bot_url: `https://t.me/hub_bot?start=cf_${id}`, expires_in: 300 } });
      }
      if (c.path === `/v1/me/confirmations/${id}`) return reply(200, { id, action: 'admin_session', decision, ip: '1.2.3.4', device: '', created_at: '2026-12-19T00:00:00Z', expires_in: 290 });
      return reply(404, { code: 'not_found', title: 'x' });
    });
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.confirm }));
    const link = await screen.findByRole('link', { name: site.settings.admin.confirm.openBot });
    expect(link).toHaveAttribute('href', `https://t.me/hub_bot?start=cf_${id}`);
    expect(assign).not.toHaveBeenCalled();
    decision = 'approved';
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/admin/'), { timeout: 4000 });
    const posts = calls.filter((c) => c.path === '/v1/auth/access/session');
    expect(posts.map((c) => c.headers.get('x-confirmation'))).toEqual([null, id]);
  });

  it('отказ в боте — понятная ошибка, админка не открывается', async () => {
    const id = 'abcdefghijklmnopqrstuvwx';
    const { assign } = await renderRow((c) => {
      if (c.path === '/v1/auth/access/status') return reply(200, { passkeys: 0, elevated: false });
      if (c.path === '/v1/auth/access/session') return reply(428, { code: 'confirmation_required', title: 'x', extra: { id, bot_url: null, expires_in: 300 } });
      return reply(200, { id, action: 'admin_session', decision: 'denied', ip: '', device: '', created_at: '2026-12-19T00:00:00Z', expires_in: 290 });
    });
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.confirm }));
    expect(await screen.findByRole('alert')).toHaveTextContent(site.settings.admin.error.denied);
    expect(assign).not.toHaveBeenCalled();
  });

  it('с ключами подтверждение входа остаётся: passkey — альтернатива, а не замок', async () => {
    const { calls, assign } = await renderRow(status(2));
    expect(await screen.findByRole('button', { name: site.settings.admin.button.passkey })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: site.settings.admin.button.confirm }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/admin/'));
    expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/auth/access/session')).toBe(true);
    expect(calls.some((c) => c.path.includes('passkey'))).toBe(false);
  });

  it('уже открытая сессия: сразу в админку, без запросов входа', async () => {
    const { calls, assign } = await renderRow(status(2, true));
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.open }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/admin/'));
    expect(calls.map((c) => c.path)).toEqual(['/v1/auth/access/status']);
  });

  it('с ключами: параметры сервера, ответ ключа уходит на проверку, затем переход', async () => {
    vi.stubGlobal('PublicKeyCredential', class {});
    let seen: PublicKeyCredentialRequestOptions | undefined;
    vi.stubGlobal('navigator', {
      credentials: {
        get: async (o: CredentialRequestOptions) => {
          seen = o.publicKey;
          return { rawId: buf(8), response: { clientDataJSON: buf(1), authenticatorData: buf(2), signature: buf(3) } };
        },
      },
    });
    const { calls, assign } = await renderRow((c) => {
      if (c.path === '/v1/auth/access/status') return reply(200, { passkeys: 1, elevated: false });
      if (c.path === '/v1/auth/access/passkey/options') return reply(200, { options: { challenge: b64(4), rpId: 'site.example', allowCredentials: [{ type: 'public-key', id: b64(8) }] } });
      return reply(204);
    });
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.passkey }));
    await vi.waitFor(() => expect(assign).toHaveBeenCalledWith('/admin/'));
    expect([...new Uint8Array(seen!.challenge as ArrayBuffer)]).toEqual([4]);
    const verify = calls.find((c) => c.path === '/v1/auth/access/passkey/verify')!;
    expect(verify.body).toEqual({ id: b64(8), client_data_json: b64(1), authenticator_data: b64(2), signature: b64(3) });
  });

  it('отмена в окне ключа и отказ сервера — сообщения, в админку не ведут', async () => {
    vi.stubGlobal('PublicKeyCredential', class {});
    vi.stubGlobal('navigator', { credentials: { get: () => Promise.reject(new DOMException('no', 'NotAllowedError')) } });
    const answer = (c: Call) => (c.path === '/v1/auth/access/status' ? reply(200, { passkeys: 1, elevated: false }) : reply(200, { options: { challenge: b64(4), rpId: 'x' } }));
    const first = await renderRow(answer);
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.passkey }));
    expect(await screen.findByRole('alert')).toHaveTextContent(site.settings.admin.error.cancelled);
    expect(first.assign).not.toHaveBeenCalled();
  });

  it('сервер отклонил ключ: «Ключ не прошёл проверку»', async () => {
    vi.stubGlobal('PublicKeyCredential', class {});
    vi.stubGlobal('navigator', { credentials: { get: async () => ({ rawId: buf(8), response: { clientDataJSON: buf(1), authenticatorData: buf(2), signature: buf(3) } }) } });
    const { assign } = await renderRow((c) => {
      if (c.path === '/v1/auth/access/status') return reply(200, { passkeys: 1, elevated: false });
      if (c.path === '/v1/auth/access/passkey/options') return reply(200, { options: { challenge: b64(4), rpId: 'x' } });
      return reply(401, { code: 'login_rejected', title: 'x', extra: { reason: 'passkey' } });
    });
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.passkey }));
    expect(await screen.findByRole('alert')).toHaveTextContent(site.settings.admin.error.rejected);
    expect(assign).not.toHaveBeenCalled();
  });

  it('браузер без passkey: понятное сообщение, запросов входа нет', async () => {
    vi.stubGlobal('navigator', { credentials: undefined });
    const { calls } = await renderRow(status(1));
    await userEvent.click(await screen.findByRole('button', { name: site.settings.admin.button.passkey }));
    expect(await screen.findByRole('alert')).toHaveTextContent(site.settings.admin.error.unsupported);
    expect(calls.map((c) => c.path)).toEqual(['/v1/auth/access/status']);
  });
});
