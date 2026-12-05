import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { PaymentsScreen } from './PaymentsScreen';

const item = (over: object = {}) => ({ id: 1, telegram_id: 555, username: 'neko', plan_code: 'pro', amount: 299, currency: 'XTR', status: 'paid', created_at: '2026-12-01T10:00:00Z', anomaly: null, ...over });
const page = (items: object[], over: object = {}) => ({ items, totals: { count: 2, paid_stars: 299, refunded_stars: 100, anomalies: 1 }, next_after: null, ...over });

afterEach(() => vi.unstubAllGlobals());

describe('оплаты', () => {
  it('показывает итоги, платёж с аномалией и заглушку возвратов', async () => {
    stubApi((c) => (c.path === '/v1/admin/payments' ? { body: page([item({ anomaly: 'amount_mismatch' })]) } : undefined));
    await renderApp(<PaymentsScreen />);
    const table = await screen.findByRole('table', { name: 'Платежи' });
    expect(within(table).getByText('@neko')).toBeInTheDocument();
    expect(within(table).getByText('amount_mismatch')).toBeInTheDocument();
    expect(screen.getByText('Возвраты')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Только аномалии' })).toHaveAttribute('aria-pressed', 'false');
  });

  it('фильтры и поиск уходят в API', async () => {
    const calls = stubApi((c) => (c.path === '/v1/admin/payments' ? { body: page([]) } : undefined));
    await renderApp(<PaymentsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Возвращены' }));
    await userEvent.click(screen.getByRole('button', { name: 'Только аномалии' }));
    await userEvent.type(screen.getByRole('searchbox', { name: 'Поиск платежа' }), '555');
    expect(await screen.findByText('Платежей не найдено')).toBeInTheDocument();
    await vi.waitFor(() => {
      const queries = calls.filter((c) => c.path === '/v1/admin/payments').map((c) => c.query);
      expect(queries.some((q) => q.includes('status=refunded') && q.includes('anomaly=true') && q.includes('q=555'))).toBe(true);
    });
  });

  it('«Показать ещё» подгружает следующую страницу по next_after', async () => {
    const urls: string[] = [];
    stubApi((c) => {
      if (c.path !== '/v1/admin/payments') return undefined;
      urls.push(c.query);
      return { body: urls.length === 1 ? page([item({ id: 9, username: 'first' })], { next_after: 9 }) : page([item({ id: 8, username: 'second' })]) };
    });
    await renderApp(<PaymentsScreen />);
    await screen.findByText('@first');
    await userEvent.click(screen.getByRole('button', { name: 'Показать ещё' }));
    expect(await screen.findByText('@second')).toBeInTheDocument();
    expect(urls[1]).toContain('after=9');
  });
});
