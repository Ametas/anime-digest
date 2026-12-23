import { commonResources, createI18n } from '@anime-hub/i18n';
import { UiProvider } from '@anime-hub/ui';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { I18nextProvider } from 'react-i18next';
import { MemoryRouter } from 'react-router';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import site from '../../../locales/ru/site.json';
import { FestStrip } from './FestStrip';
import { LookEffects } from './LookEffects';
import { LookSettings } from './LookSettings';
import { MascotLayer } from './MascotLayer';
import { MASCOTS } from './mascots';
import { resetPrefsCache } from './prefs';

const appearance = (over: object = {}) => ({ holiday: 'auto', season: 'auto', fx: true, updated_at: '2026-12-01T00:00:00Z', ...over });

function stub(admin: object) {
  vi.stubGlobal('fetch', async (input: RequestInfo | URL) => {
    const path = new URL((input as Request).url).pathname.replace('/api', '');
    const ok = (b: unknown) => new Response(JSON.stringify(b), { status: 200, headers: { 'content-type': 'application/json' } });
    if (path === '/v1/site/appearance') return ok(admin);
    if (path === '/v1/me/entitlements') return ok({ features: [], plan: { code: 'free', name: 'Free' } });
    return new Response('{}', { status: 404, headers: { 'content-type': 'application/problem+json' } });
  });
}

async function renderUi(ui: React.ReactNode) {
  const i18n = await createI18n({ ru: { ...commonResources.ru, site } });
  return render(
    <I18nextProvider i18n={i18n}>
      <QueryClientProvider client={new QueryClient({ defaultOptions: { queries: { retry: false } } })}>
        <UiProvider><MemoryRouter>{ui}</MemoryRouter></UiProvider>
      </QueryClientProvider>
    </I18nextProvider>,
  );
}

beforeEach(() => { localStorage.clear(); resetPrefsCache(); vi.useFakeTimers({ toFake: ['Date'] }); vi.setSystemTime(new Date(2026, 11, 4, 12)); });
afterEach(() => { vi.useRealTimers(); vi.unstubAllGlobals(); document.documentElement.removeAttribute('data-fest'); });

describe('применение вида к странице', () => {
  it('праздник по календарю: тема, сезон и оформление пишутся в html', async () => {
    stub(appearance());
    await renderUi(<LookEffects />);
    await vi.waitFor(() => expect(document.documentElement.dataset.fest).toBe('1'));
    expect(document.documentElement.dataset.look).toBe('amoled');
    expect(document.documentElement.dataset.season).toBe('winter');
  });

  it('выбор администратора: сезон лета для всех и праздник выключен', async () => {
    stub(appearance({ season: 'summer', holiday: 'off' }));
    await renderUi(<LookEffects />);
    await vi.waitFor(() => expect(document.documentElement.dataset.season).toBe('summer'));
    expect(document.documentElement.dataset.fest).toBe('0');
  });

  it('личный сезон сильнее выбора администратора', async () => {
    localStorage.setItem('look-prefs', JSON.stringify({ season: 'spring' }));
    stub(appearance({ season: 'summer' }));
    await renderUi(<LookEffects />);
    await vi.waitFor(() => expect(document.documentElement.dataset.season).toBe('spring'));
  });
});

describe('настройки вида', () => {
  it('тема меняется и запоминается на устройстве', async () => {
    stub(appearance());
    await renderUi(<><LookEffects /><LookSettings /></>);
    await userEvent.click(await screen.findByRole('radio', { name: 'Светлая сезонная тема' }));
    expect(JSON.parse(localStorage.getItem('look-prefs')!).look).toBe('light');
    await vi.waitFor(() => expect(document.documentElement.dataset.look).toBe('light'));
  });

  it('запрет эффектов администратором виден в пояснении, праздник — в строке оформления', async () => {
    stub(appearance({ fx: false }));
    await renderUi(<LookSettings />);
    expect(await screen.findByText(/Сейчас отключены администратором сайта/)).toBeInTheDocument();
    expect(screen.getByText(/Сейчас на сайте: Новый год/)).toBeInTheDocument();
  });

  it('не нарисованный праздник называется заготовкой', async () => {
    stub(appearance({ holiday: 'halloween' }));
    await renderUi(<LookSettings />);
    expect(await screen.findByText(/Хэллоуин», но его оформление ещё не нарисовано/)).toBeInTheDocument();
  });

  it('сезон выбирается сегментами; «Персональные рекомендации» — заготовка со «Скоро»', async () => {
    stub(appearance());
    await renderUi(<LookSettings />);
    await userEvent.click(await screen.findByRole('radio', { name: 'Осень' }));
    expect(JSON.parse(localStorage.getItem('look-prefs')!).season).toBe('autumn');
    expect(screen.getByRole('switch', { name: 'Персональные рекомендации' })).toBeDisabled();
    expect(screen.getByText('Скоро')).toBeInTheDocument();
  });

  it('маскот на фоне: по умолчанию маскот дня, выбор и выключение запоминаются на устройстве', async () => {
    stub(appearance());
    const { container } = await renderUi(<><LookEffects /><LookSettings /></>);
    const layer = () => container.querySelector<HTMLElement>('[data-mascot]');
    expect(layer()).not.toBeNull();
    expect(layer()).toHaveAttribute('aria-hidden', 'true');
    await userEvent.click(await screen.findByRole('combobox', { name: 'Какой маскот' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Рэй' }));
    expect(layer()?.dataset.mascot).toBe('rei');
    expect(JSON.parse(localStorage.getItem('look-prefs')!).mascot).toBe('rei');
    await userEvent.click(screen.getByRole('combobox', { name: 'Поза' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Поправляет очки' }));
    expect(layer()?.dataset.pose).toBe('glasses');
    // у другого маскота позы свои
    await userEvent.click(screen.getByRole('combobox', { name: 'Какой маскот' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Трон' }));
    expect(layer()?.dataset.pose).toBe('base');
    expect(screen.queryByRole('combobox', { name: 'Поза' })).toBeNull();
    expect(JSON.parse(localStorage.getItem('look-prefs')!).pose).toBe('auto');
    await userEvent.click(screen.getByRole('switch', { name: 'Маскот на фоне' }));
    expect(layer()).toBeNull();
    expect(screen.queryByRole('combobox', { name: 'Какой маскот' })).toBeNull();
    expect(JSON.parse(localStorage.getItem('look-prefs')!).mascotOn).toBe(false);
  });

  it('поза меняется на открытой странице, маскот дня остаётся', async () => {
    stub(appearance());
    vi.useFakeTimers({ now: new Date(2026, 11, 23, 13, 0), toFake: ['Date', 'setTimeout', 'clearTimeout'] });
    try {
      const { container } = render(<MascotLayer choice="kai" pose="auto" glow themeEyes={false} />);
      const layer = () => container.querySelector<HTMLElement>('[data-mascot]')!.dataset;
      const before = layer().pose;
      act(() => { vi.advanceTimersByTime(119 * 60_000); });
      expect(layer().pose).toBe(before);
      act(() => { vi.advanceTimersByTime(2 * 60_000); });
      expect(layer().pose).not.toBe(before);
      expect(layer().mascot).toBe('kai');
    } finally {
      vi.useRealTimers();
    }
  });

  it('прежний маскот растворяется и убирается, на фоне остаётся один', async () => {
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: false, media: query, addEventListener() {}, removeEventListener() {}, addListener() {}, removeListener() {}, dispatchEvent: () => false }));
    const layer = (choice: string) => <MascotLayer choice={choice} pose="base" glow themeEyes={false} />;
    const { container, rerender } = render(layer('aya'));
    rerender(layer('kai'));
    expect(container.children).toHaveLength(2);
    expect(container.querySelectorAll('[data-mascot]')).toHaveLength(1);
    await vi.waitFor(() => expect(container.children).toHaveLength(1));
    expect(container.querySelector<HTMLElement>('[data-mascot]')?.dataset.mascot).toBe('kai');
  });

  it('глаза светятся у маскота с разметкой, пока включены эффекты; в цвет темы — по переключателю', async () => {
    stub(appearance());
    localStorage.setItem('look-prefs', JSON.stringify({ mascot: 'rei', pose: 'base' }));
    const { container } = await renderUi(<><LookEffects /><LookSettings /></>);
    const iris = () => container.querySelector('[data-mascot] svg circle[r="0.94"]');
    expect(iris()).toHaveAttribute('fill', '#ff692d');
    // у Макимы круглый зрачок и два кольца
    expect(container.querySelectorAll('[data-mascot] svg .ring')).toHaveLength(4);
    document.documentElement.style.setProperty('--accent', '#a78bfa');
    await userEvent.click(await screen.findByRole('switch', { name: 'Глаза в цвет темы' }));
    expect(iris()).toHaveAttribute('fill', '#a78bfa');
    document.documentElement.style.removeProperty('--accent');
    await userEvent.click(screen.getByRole('switch', { name: 'Сезонные эффекты' }));
    expect(iris()).toBeNull();
    expect(container.querySelector('[data-mascot]')).not.toBeNull();
  });

  it.each(MASCOTS.flatMap((m) => m.poses.map((p) => ({ id: m.id, pose: p.id }))))('у маскота $id в позе $pose светятся все видимые глаза', async ({ id, pose }) => {
    stub(appearance());
    localStorage.setItem('look-prefs', JSON.stringify({ mascot: id, pose }));
    const { container } = await renderUi(<LookEffects />);
    const layer = container.querySelector(`[data-mascot="${id}"]`);
    const visible = pose === 'lily' ? 0 : pose === 'hourglass' || pose === 'popcorn' ? 1 : 2;
    expect(layer?.querySelectorAll('svg .pupil')).toHaveLength(visible);
  });

  it('выключенное оформление не рисует праздник', async () => {
    stub(appearance());
    await renderUi(<><LookEffects /><LookSettings /></>);
    await userEvent.click(await screen.findByRole('switch', { name: 'Праздничное оформление' }));
    await vi.waitFor(() => expect(document.documentElement.dataset.fest).toBe('0'));
  });
});

describe('праздничная полоса', () => {
  it('отсчёт до Нового года считает дни, часы, минуты и секунды', async () => {
    vi.setSystemTime(new Date(2026, 11, 31, 22, 58, 30));
    await renderUi(<FestStrip />);
    const timer = screen.getByRole('timer', { name: 'До Нового года' });
    expect(timer).toHaveTextContent('0дн');
    expect(timer).toHaveTextContent('01ч');
    expect(timer).toHaveTextContent('01мин');
    expect(timer).toHaveTextContent('30сек');
    expect(screen.getByText('С наступающим!')).toBeInTheDocument();
  });

  it('первую неделю января — поздравление без отсчёта', async () => {
    vi.setSystemTime(new Date(2027, 0, 3, 12));
    await renderUi(<FestStrip />);
    expect(screen.getByText('С Новым 2027 годом!')).toBeInTheDocument();
    expect(screen.queryByRole('timer')).toBeNull();
  });

  it('тикает раз в секунду', async () => {
    vi.useRealTimers();
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    vi.setSystemTime(new Date(2026, 11, 31, 23, 59, 50));
    await renderUi(<FestStrip />);
    expect(screen.getByRole('timer')).toHaveTextContent('50сек'.replace('50', '10'));
    act(() => { vi.advanceTimersByTime(3000); });
    expect(screen.getByRole('timer')).toHaveTextContent('07сек');
  });
});
