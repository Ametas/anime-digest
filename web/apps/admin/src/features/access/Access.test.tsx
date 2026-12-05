import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { PasskeysPanel } from './PasskeysPanel';

const buf = (...bytes: number[]) => new Uint8Array(bytes).buffer;
const b64 = (...bytes: number[]) => btoa(String.fromCharCode(...bytes)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
const key = (over: object = {}) => ({ id: 1, name: 'Рабочий ноутбук', created_at: '2026-12-01T10:00:00Z', last_used_at: null, ...over });
const OPTIONS = {
  challenge: b64(1, 2), rp: { id: 'site.example', name: 'Anime Hub' }, user: { id: b64(9), name: 'tg1', displayName: 'tg1' },
  pubKeyCredParams: [{ type: 'public-key', alg: -7 }], excludeCredentials: [],
};

function stubBrowser(create: () => unknown) {
  vi.stubGlobal('PublicKeyCredential', class {});
  vi.stubGlobal('navigator', { credentials: { create } });
}

afterEach(() => vi.unstubAllGlobals());

describe('passkey администратора', () => {
  it('показывает ключи и состояние защиты; без ключей — пустое состояние и «Без ключа»', async () => {
    stubBrowser(() => null);
    stubApi((c) => (c.path === '/v1/admin/passkeys' ? { body: [key(), key({ id: 2, name: 'Телефон', last_used_at: '2026-12-02T09:00:00Z' })] } : undefined));
    await renderApp(<PasskeysPanel />);
    const table = await screen.findByRole('table', { name: 'Ключи' });
    expect(within(table).getByText('Телефон')).toBeInTheDocument();
    expect(within(table).getByText('ещё не использовался')).toBeInTheDocument();
    expect(screen.getByText('Защищено ключом')).toBeInTheDocument();
  });

  it('пока ключей нет — подсказка и «Без ключа»', async () => {
    stubBrowser(() => null);
    stubApi((c) => (c.path === '/v1/admin/passkeys' ? { body: [] } : undefined));
    await renderApp(<PasskeysPanel />);
    expect(await screen.findByText('Ключей нет')).toBeInTheDocument();
    expect(screen.getByText('Без ключа')).toBeInTheDocument();
  });

  it('добавление: имя обязательно, параметры с сервера, окно ключа, ответ уходит с именем', async () => {
    stubBrowser(() => ({ rawId: buf(5), response: { clientDataJSON: buf(1), attestationObject: buf(2) } }));
    const calls = stubApi((c) => {
      if (c.path === '/v1/admin/passkeys' && c.method === 'GET') return { body: [] };
      if (c.path === '/v1/admin/passkeys/options') return { body: { options: OPTIONS } };
      if (c.path === '/v1/admin/passkeys' && c.method === 'POST') return { status: 201, body: key() };
      return undefined;
    });
    await renderApp(<PasskeysPanel />);
    const add = await screen.findByRole('button', { name: 'Добавить passkey' });
    expect(add).toBeDisabled();
    await userEvent.type(screen.getByLabelText('Название ключа'), '  Рабочий ноутбук ');
    await userEvent.click(add);
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/passkeys')).toBe(true));
    const post = calls.find((c) => c.method === 'POST' && c.path === '/v1/admin/passkeys')!;
    expect(post.body).toEqual({ name: 'Рабочий ноутбук', id: b64(5), client_data_json: b64(1), attestation_object: b64(2) });
    expect(post.headers.get('x-requested-with')).toBe('anime-hub');
  });

  it('отказ в окне ключа ничего не отправляет', async () => {
    stubBrowser(() => Promise.reject(new DOMException('no', 'NotAllowedError')));
    const calls = stubApi((c) => {
      if (c.path === '/v1/admin/passkeys' && c.method === 'GET') return { body: [] };
      if (c.path === '/v1/admin/passkeys/options') return { body: { options: OPTIONS } };
      return undefined;
    });
    await renderApp(<PasskeysPanel />);
    await userEvent.type(await screen.findByLabelText('Название ключа'), 'Ключ');
    await userEvent.click(screen.getByRole('button', { name: 'Добавить passkey' }));
    await vi.waitFor(() => expect(calls.some((c) => c.path === '/v1/admin/passkeys/options')).toBe(true));
    expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/passkeys')).toBe(false);
  });

  it('удаление в два шага: первый клик только просит подтверждения', async () => {
    stubBrowser(() => null);
    const calls = stubApi((c) => {
      if (c.path === '/v1/admin/passkeys' && c.method === 'GET') return { body: [key()] };
      if (c.path === '/v1/admin/passkeys/1' && c.method === 'DELETE') return { status: 204, body: undefined };
      return undefined;
    });
    await renderApp(<PasskeysPanel />);
    await userEvent.click(await screen.findByRole('button', { name: 'Удалить' }));
    expect(calls.some((c) => c.method === 'DELETE')).toBe(false);
    await userEvent.click(screen.getByRole('button', { name: 'Подтвердить удаление' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'DELETE' && c.path === '/v1/admin/passkeys/1')).toBe(true));
  });

  it('браузер без passkey: сообщение вместо формы', async () => {
    vi.stubGlobal('navigator', { credentials: undefined });
    stubApi((c) => (c.path === '/v1/admin/passkeys' ? { body: [] } : undefined));
    await renderApp(<PasskeysPanel />);
    expect(await screen.findByText(/не умеет passkey/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Добавить passkey' })).toBeNull();
  });
});
