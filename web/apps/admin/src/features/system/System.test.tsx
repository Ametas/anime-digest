import { screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { SystemScreen } from './SystemScreen';

const SYSTEM = {
  version: '0.9.1', started_at: '2026-12-04T10:00:00Z', uptime_secs: 3700, db_size_bytes: 5_000_000,
  tables: [{ name: 'catalog.titles', rows: 4500, size_bytes: 2_000_000 }], migrations_applied: 31, last_migration: '0031_admin_block',
  outbox_pending: 2, outbox_oldest_secs: 90, redis_ok: true,
};

afterEach(() => vi.unstubAllGlobals());

describe('база и система', () => {
  it('показывает версию, базу, таблицы и состояние Redis', async () => {
    stubApi((c) => (c.path === '/v1/admin/system' ? { body: SYSTEM } : undefined));
    await renderApp(<SystemScreen />);
    expect(await screen.findByText('0.9.1')).toBeInTheDocument();
    expect(screen.getByText('0031_admin_block')).toBeInTheDocument();
    expect(within(screen.getByRole('table', { name: 'Крупнейшие таблицы' })).getByText('catalog.titles')).toBeInTheDocument();
  });

  it('при недоступном Redis показывает «нет связи»', async () => {
    stubApi((c) => (c.path === '/v1/admin/system' ? { body: { ...SYSTEM, redis_ok: false } } : undefined));
    await renderApp(<SystemScreen />);
    expect(await screen.findByText('нет связи')).toBeInTheDocument();
  });

  it('сводка нарушений CSP: что заблокировано, где, сколько раз; пустая — понятным текстом', async () => {
    const report = { id: 1, directive: 'script-src-elem', blocked: 'inline', section: '/anime', source: '', sample: 'alert(1)', count: 3, first_seen: '2026-12-19T09:00:00Z', last_seen: '2026-12-19T10:00:00Z' };
    stubApi((c) => (c.path === '/v1/admin/system' ? { body: SYSTEM } : c.path === '/v1/admin/csp-reports' ? { body: { items: [report] } } : undefined));
    await renderApp(<SystemScreen />);
    const table = await screen.findByRole('table', { name: 'Нарушения CSP сайта' });
    expect(within(table).getByText('alert(1)')).toBeInTheDocument();
    expect(within(table).getByText('/anime')).toBeInTheDocument();
  });

  it('без нарушений — пустое состояние', async () => {
    stubApi((c) => (c.path === '/v1/admin/system' ? { body: SYSTEM } : c.path === '/v1/admin/csp-reports' ? { body: { items: [] } } : undefined));
    await renderApp(<SystemScreen />);
    expect(await screen.findByText('Нарушений нет')).toBeInTheDocument();
  });
});
