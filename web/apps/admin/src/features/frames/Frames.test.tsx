import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { FramesScreen } from './FramesScreen';

afterEach(() => vi.unstubAllGlobals());

const MODELS = ['cvc:deepseek-v4.1-flash-1214', 'cvc:kimi-k3.2-flash'];
type Frame = { id: string; mark: string | null; picked_by: string[]; unfit_by: string[] };
const frame = (id: string, extra: Partial<Frame> = {}): Frame => ({ id, mark: null, picked_by: [], unfit_by: [], ...extra });
const set = (frames: Frame[], extra: object = {}) => ({ id: 3, asked: false, running: false, ready: frames.some((f) => f.mark === 'good') && frames.some((f) => f.mark === 'bad'), chance: 0.25, models: [], titles: [{ title_id: 1, name: 'Врата Штейна', frames }], ...extra });
const result = { model: MODELS[0], done: 20, total: 20, errors: [], picks: 60, good: 45, bad: 3, never: 0, never_shown: 4, never_caught: 3, good_rejected: 1, steady: 0.7, avg_latency_ms: 8200 };

function api(first: ReturnType<typeof set> | null) {
  let test = first;
  let pickers: object = { main: MODELS[1], second: MODELS[0], chosen: false };
  return stubApi((c) => {
    if (c.path === '/v1/admin/arena/settings') return { body: { site_model: null, site_guard: null, models: MODELS.map((model) => ({ model, provider: 'cvc', supports_effort: false, effort: null })) } };
    if (c.path === '/v1/admin/arena/frames' && c.method === 'POST') { test = set([frame('11'), frame('12')]); return { status: 201, body: test }; }
    if (c.path === '/v1/admin/arena/frames') return { body: { test, pickers } };
    if (c.path === '/v1/admin/arena/frames/pickers') { pickers = { ...(c.body as object), chosen: true }; return { body: { test, pickers } }; }
    const marked = /marks\/(\w+)$/.exec(c.path)?.[1];
    if (marked) { test = set(test!.titles[0]!.frames.map((f) => (f.id === marked ? { ...f, mark: (c.body as { mark: string | null }).mark } : f))); return { body: test }; }
    if (c.path.endsWith('/ask')) { test = { ...test!, asked: true, models: [result] as never[], titles: [{ title_id: 1, name: 'Врата Штейна', frames: [frame('11', { mark: 'good', picked_by: [MODELS[0]!] }), frame('12', { mark: 'bad', unfit_by: [MODELS[0]!] })] }] }; return { status: 202, body: test }; }
    return undefined;
  });
}

describe('проверка моделей на кадрах', () => {
  it('собрать набор, отметить, спросить модель: отметки закрываются, видны выбор и итоги', async () => {
    const calls = api(null);
    await renderApp(<FramesScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Собрать набор' }));
    const first = await screen.findByRole('group', { name: 'Кадр 1, Врата Штейна' });
    const second = screen.getByRole('group', { name: 'Кадр 2, Врата Штейна' });
    expect(screen.getByRole('img', { name: 'Кадр 1, Врата Штейна' })).toHaveAttribute('src', '/api/v1/admin/arena/frames/3/pictures/11');

    const ask = screen.getByRole('button', { name: 'Спросить модели' });
    await userEvent.click(await screen.findByRole('button', { name: MODELS[0] }));
    await userEvent.click(within(first).getByRole('button', { name: 'Удачный' }));
    expect(ask).toBeDisabled();
    await userEvent.click(within(second).getByRole('button', { name: 'Плохой' }));
    expect(await screen.findByText('Отмечено 2 из 2')).toBeInTheDocument();
    expect(within(first).getByRole('button', { name: 'Удачный' })).toHaveAttribute('aria-pressed', 'true');
    await vi.waitFor(() => expect(ask).toBeEnabled());

    await userEvent.click(ask);
    expect(await screen.findByText('Выбрала deepseek-v4.1-flash-1214')).toBeInTheDocument();
    expect(screen.getByText('Забраковала deepseek-v4.1-flash-1214')).toBeInTheDocument();
    expect(calls.find((c) => c.path.endsWith('/ask'))?.body).toEqual({ models: [MODELS[0]] });
    expect(within(first).getByRole('button', { name: 'Удачный' })).toBeDisabled();
    const row = within(screen.getByRole('table', { name: 'Кто совпал с вами' })).getAllByRole('row')[1]!;
    for (const cell of [/75\s?%/, '3 из 4', '8 с']) expect(within(row).getByText(cell)).toBeInTheDocument();
  });

  it('повторное нажатие снимает отметку, новый набор просит подтверждения', async () => {
    const calls = api(set([frame('11', { mark: 'good' }), frame('12')]));
    await renderApp(<FramesScreen />);
    const first = await screen.findByRole('group', { name: 'Кадр 1, Врата Штейна' });
    await userEvent.click(within(first).getByRole('button', { name: 'Удачный' }));
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ mark: null }));
    await userEvent.click(screen.getByRole('button', { name: 'Новый набор' }));
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
    await userEvent.click(screen.getByRole('button', { name: 'Точно? Этот набор скроется' }));
    await vi.waitFor(() => expect(calls.some((c) => c.method === 'POST')).toBe(true));
  });

  it('кто выбирает кадры: сначала по проверке, потом как решил владелец', async () => {
    const calls = api(set([frame('11')]));
    await renderApp(<FramesScreen />);
    const main = await screen.findByRole('combobox', { name: 'Главная модель' });
    expect(main).toHaveTextContent('Лучшая по проверке: cvc:kimi-k3.2-flash');
    expect(screen.getByText('Сейчас по итогам проверки')).toBeInTheDocument();
    await userEvent.click(main);
    await userEvent.click(await screen.findByRole('option', { name: MODELS[0] }));
    // вторая не может совпасть с главной
    await vi.waitFor(() => expect(calls.find((c) => c.method === 'PUT')?.body).toEqual({ main: MODELS[0], second: null }));
    await vi.waitFor(() => expect(screen.queryByText('Сейчас по итогам проверки')).toBeNull());
  });

  it('провайдер не принимает картинки — причина видна', async () => {
    api(set([frame('11', { mark: 'good' }), frame('12', { mark: 'bad' })], { asked: true, models: [{ ...result, picks: 0, good: 0, steady: null, avg_latency_ms: null, errors: ['deepseek answered 400: images are not supported'] }] }));
    await renderApp(<FramesScreen />);
    expect(await screen.findByText(/images are not supported/)).toBeInTheDocument();
  });
});
