import { screen } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { OverviewScreen } from './OverviewScreen';

const day = (n: number, count: number) => ({ day: `2026-12-${String(n).padStart(2, '0')}`, count, stars: count * 10 });
const OVERVIEW = {
  users: { total: 1200, new_7d: 14, active_7d: 300, pro: 80, blocked: 3 },
  money: { stars_1d: 10, stars_7d: 70, stars_30d: 300, stars_total: 5000, payments_30d: 9, refunded_30d: 1, anomalies: 2 },
  titles: 4500, open_quarantine: 6, outbox_pending: 0,
  signups_14d: [day(1, 2), day(2, 5)], payments_14d: [day(1, 1), day(2, 3)],
};

afterEach(() => vi.unstubAllGlobals());

describe('обзор', () => {
  it('показывает плитки пользователей, денег, каталога и графики', async () => {
    stubApi((c) => (c.path === '/v1/admin/overview' ? { body: OVERVIEW } : undefined));
    await renderApp(<OverviewScreen />);
    // заголовки панелей есть и у заглушки загрузки: ждём настоящую плитку
    expect(await screen.findByText('Тайтлов в каталоге')).toBeInTheDocument();
    expect(screen.getByText('Деньги')).toBeInTheDocument();
    expect(screen.getByText('Открыто в карантине')).toBeInTheDocument();
    expect(screen.getAllByText('Регистрации за 14 дней').length).toBeGreaterThan(0);
  });

  it('пока сводка грузится, на месте плиток заглушки, а не пустота', async () => {
    stubApi((c) => (c.path === '/v1/admin/overview' ? { body: OVERVIEW, delay: 200 } : undefined));
    await renderApp(<OverviewScreen />);
    expect(screen.getByRole('status', { name: 'Загрузка' })).toBeInTheDocument();
    expect(screen.getByText('Деньги')).toBeInTheDocument();
    expect(await screen.findByText('Тайтлов в каталоге')).toBeInTheDocument();
    expect(screen.queryByRole('status', { name: 'Загрузка' })).toBeNull();
  });

  it('при ошибке API показывает сообщение', async () => {
    stubApi((c) => (c.path === '/v1/admin/overview' ? { status: 500, body: {} } : undefined));
    await renderApp(<OverviewScreen />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось загрузить сводку.');
  });
});
