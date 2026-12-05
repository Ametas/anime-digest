import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { ProvidersPanel } from './ProvidersPanel';
import { QuarantinePanel } from './QuarantinePanel';

afterEach(() => vi.unstubAllGlobals());

const provider = (over: object) => ({ provider: 'shikimori', enabled: true, blocked_by_policy: false, policy: {}, health: { breaker: 'closed', ok_count: 12, error_count: 1, opened_count: 0, last_error: 'timeout', last_error_at: '2026-12-04T10:00:00Z' }, ...over });

describe('каталог в админке', () => {
  it('источники: заморожен политикой, предохранитель и последняя ошибка', async () => {
    stubApi((c) => (c.path === '/v1/admin/catalog/providers' ? { body: { providers: [provider({}), provider({ provider: 'mal', enabled: false, blocked_by_policy: true, health: null })] } } : undefined));
    await renderApp(<ProvidersPanel />);
    const table = await screen.findByRole('table', { name: 'Источники' });
    const mal = within(table).getByRole('row', { name: /mal/ });
    expect(within(mal).getByText('заморожен')).toBeInTheDocument();
    expect(within(table).getByRole('row', { name: /shikimori/ })).toHaveTextContent('timeout');
  });

  it('карантин: пустой список и закрытие случая', async () => {
    const items = [{ id: 3, provider: 'annict', external_id: 'x1', kind: 'ambiguous', detail: 'два кандидата', status: 'open', candidates: [], created_at: '2026-12-04T10:00:00Z' }];
    const calls = stubApi((c) => (c.path === '/v1/admin/catalog/quarantine' ? { body: { items, open_total: 1 } } : c.path === '/v1/admin/catalog/quarantine/3/ignore' ? { status: 204 } : undefined));
    await renderApp(<QuarantinePanel />);
    expect(await screen.findByText('два кандидата')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Игнорировать' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST' && c.path === '/v1/admin/catalog/quarantine/3/ignore')).toBe(true));
  });

  it('карантин без случаев говорит об этом', async () => {
    stubApi((c) => (c.path === '/v1/admin/catalog/quarantine' ? { body: { items: [], open_total: 0 } } : undefined));
    await renderApp(<QuarantinePanel />);
    expect(await screen.findByText('Открытых случаев нет.')).toBeInTheDocument();
  });
});
