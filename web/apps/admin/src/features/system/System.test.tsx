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
});
