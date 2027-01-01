import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { renderApp, stubApi } from '../../test-utils';
import { OpinionsScreen } from '.';

afterEach(() => vi.unstubAllGlobals());

const OVERVIEW = { models: ['deepseek:chat'], max_titles: 3000, drafts: 3, flagged: 1, approved: 7, rejected: 0 };
const RUN = { id: 4, model: 'deepseek:chat', status: 'done', planned: 10, done: 9, failed: 1, cost: 0.12, error: 'timeout', created_at: '2027-01-01T10:00:00Z', finished_at: null };
const ITEM = { title_id: 11, lang: 'ru', name: 'Дракон-горничная', slug: 'maid', media_type: 'anime', year: 2017, description: 'Дракон живёт дома.', mascot: 'aya', text: 'Бери, если устал.', status: 'draft', notes: ['длина 17 знаков'], updated_at: '2027-01-01T10:00:00Z' };

function api(over: { run?: object; item?: object; items?: object[] } = {}) {
  return stubApi((c) => {
    if (c.path === '/v1/admin/opinions') return { body: OVERVIEW };
    if (c.path === '/v1/admin/opinions/preview') return { body: { titles: 5, texts: 9, pending_titles: 800, estimated_cost: 0.5 } };
    if (c.path === '/v1/admin/opinions/runs') return c.method === 'POST' ? { status: 201, body: RUN } : { body: [{ ...RUN, ...over.run }] };
    if (c.path === '/v1/admin/opinions/runs/4/stop') return { body: { ...RUN, status: 'stopped' } };
    if (c.path === '/v1/admin/opinions/bulk') return { body: { changed: 1 } };
    if (c.path === '/v1/admin/opinions/approve') return { body: { approved: 2 } };
    if (c.path === '/v1/admin/opinions/texts') return { body: { items: over.items ?? [{ ...ITEM, ...over.item }], total: over.items?.length ?? 1 } };
    if (c.path === '/v1/admin/opinions/texts/11/ru') return { body: ITEM };
    return undefined;
  });
}

const sent = (calls: ReturnType<typeof api>, method: string, path: string) => calls.find((c) => c.method === method && c.path === path);

describe('мнения маскотов в админке', () => {
  it('запустить можно только оценённое: смена поля прячет кнопку', async () => {
    const calls = api();
    await renderApp(<OpinionsScreen />);
    const estimate = await screen.findByRole('button', { name: 'Оценить' });
    await vi.waitFor(() => expect(estimate).toBeEnabled());
    expect(screen.queryByRole('button', { name: /^Запустить/ })).not.toBeInTheDocument();
    await userEvent.click(estimate);
    expect(await screen.findByText(/Тайтлов: 5 из 800 без текста\. Текстов: 9\. Примерная цена: 0,50/)).toBeInTheDocument();
    expect(sent(calls, 'GET', '/v1/admin/opinions/preview')?.query).toBe('?model=deepseek%3Achat&limit=5&langs=ru%2Cen&media=anime');
    await userEvent.click(screen.getByRole('button', { name: 'английский' }));
    expect(screen.queryByRole('button', { name: /^Запустить/ })).not.toBeInTheDocument();
    await userEvent.click(estimate);
    await userEvent.click(await screen.findByRole('button', { name: 'Запустить (9)' }));
    await vi.waitFor(() => expect(sent(calls, 'POST', '/v1/admin/opinions/runs')?.body).toEqual({ model: 'deepseek:chat', limit: 5, langs: ['ru'], media: 'anime' }));
  });

  it('идущий запуск останавливается вторым нажатием', async () => {
    const calls = api({ run: { status: 'running' } });
    await renderApp(<OpinionsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Остановить' }));
    expect(sent(calls, 'POST', '/v1/admin/opinions/runs/4/stop')).toBeUndefined();
    await userEvent.click(screen.getByRole('button', { name: 'Точно остановить?' }));
    await vi.waitFor(() => expect(sent(calls, 'POST', '/v1/admin/opinions/runs/4/stop')).toBeDefined());
  });

  it('текст правят и пускают на сайт, замечания видны рядом', async () => {
    const calls = api();
    await renderApp(<OpinionsScreen />);
    const card = await screen.findByRole('article', { name: 'Дракон-горничная, русский' });
    expect(within(card).getByText('длина 17 знаков')).toBeInTheDocument();
    const field = within(card).getByRole('textbox', { name: 'Текст: Дракон-горничная, русский' });
    await userEvent.clear(field);
    await userEvent.type(field, 'Новый текст.');
    await userEvent.click(within(card).getByRole('button', { name: 'На сайт' }));
    await vi.waitFor(() => expect(sent(calls, 'PUT', '/v1/admin/opinions/texts/11/ru')?.body).toEqual({ text: 'Новый текст.', status: 'approved' }));
  });

  it('спорные тексты отдельным чипом, чистые одобряются разом', async () => {
    const calls = api();
    await renderApp(<OpinionsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Одобрить все без замечаний (2)' }));
    await userEvent.click(screen.getByRole('button', { name: 'Точно одобрить 2?' }));
    await vi.waitFor(() => expect(sent(calls, 'POST', '/v1/admin/opinions/approve')).toBeDefined());
    await userEvent.click(screen.getByRole('button', { name: 'С замечаниями 1' }));
    await vi.waitFor(() => expect(calls.some((c) => c.query.includes('status=draft') && c.query.includes('flagged=true'))).toBe(true));
  });

  it('одобренный текст можно убрать с сайта', async () => {
    const calls = api({ item: { status: 'approved', notes: [] } });
    await renderApp(<OpinionsScreen />);
    await userEvent.click(await screen.findByRole('button', { name: 'Убрать с сайта' }));
    await vi.waitFor(() => expect(sent(calls, 'PUT', '/v1/admin/opinions/texts/11/ru')?.body).toEqual({ text: ITEM.text, status: 'draft' }));
  });

  const MANY = [1, 2, 3, 4, 5].map((n) => ({ ...ITEM, title_id: n, name: `Тайтл ${n}` }));
  const box = (n: number) => screen.getByRole('checkbox', { name: `Выбрать: Тайтл ${n}, русский` });
  const picked = () => screen.getAllByRole('checkbox').flatMap((b, i) => ((b as HTMLInputElement).checked ? [i + 1] : []));

  it('Shift выбирает диапазон, Ctrl по одному, Ctrl+A все, Esc снимает', async () => {
    api({ items: MANY });
    await renderApp(<OpinionsScreen />);
    await screen.findByRole('article', { name: 'Тайтл 1, русский' });
    const user = userEvent.setup();
    const title = (n: number) => screen.getByRole('heading', { name: `Тайтл ${n}, 2017` });
    await user.click(title(2));
    expect(picked()).toEqual([]);
    await user.keyboard('{Control>}');
    await user.click(title(2));
    await user.keyboard('{/Control}{Shift>}');
    await user.click(box(4));
    await user.keyboard('{/Shift}{Control>}');
    await user.click(title(3));
    await user.keyboard('{/Control}');
    expect(picked()).toEqual([2, 4]);
    await user.keyboard('{Control>}[KeyA]{/Control}');
    expect(picked()).toEqual([1, 2, 3, 4, 5]);
    await user.keyboard('{Escape}');
    expect(picked()).toEqual([]);
  });

  it('выбранные удаляются одним запросом после подтверждения', async () => {
    const calls = api({ items: MANY });
    await renderApp(<OpinionsScreen />);
    await screen.findByRole('article', { name: 'Тайтл 1, русский' });
    await userEvent.click(box(1));
    await userEvent.click(box(3));
    expect(screen.getByText('Выбрано: 2')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Удалить' }));
    expect(sent(calls, 'POST', '/v1/admin/opinions/bulk')).toBeUndefined();
    await userEvent.click(screen.getByRole('button', { name: 'Точно удалить 2?' }));
    await vi.waitFor(() => expect(sent(calls, 'POST', '/v1/admin/opinions/bulk')?.body).toEqual({ action: 'delete', items: [{ title_id: 1, lang: 'ru' }, { title_id: 3, lang: 'ru' }] }));
    await vi.waitFor(() => expect(picked()).toEqual([]));
  });

  it('маскота меняют у выбранных, причина его выбора видна в карточке', async () => {
    const calls = api({ item: { voice: { mascot: 'aya', reason: 'уютная история', manual: false } } });
    await renderApp(<OpinionsScreen />);
    expect(await screen.findByText('Почему Ая: уютная история')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('checkbox'));
    await userEvent.click(screen.getByRole('combobox', { name: /Сменить маскота/ }));
    await userEvent.click(await screen.findByRole('option', { name: 'Кай' }));
    await userEvent.click(screen.getByRole('button', { name: 'Отдать и переписать: Кай' }));
    await userEvent.click(screen.getByRole('button', { name: 'Точно? Тексты уйдут на переписывание' }));
    await vi.waitFor(() => expect(sent(calls, 'POST', '/v1/admin/opinions/bulk')?.body).toEqual({ action: 'voice', mascot: 'kai', items: [{ title_id: 11, lang: 'ru' }] }));
  });

  it('текст с несохранённой правкой не выбирается: общее действие её бы потеряло', async () => {
    api({ items: MANY });
    await renderApp(<OpinionsScreen />);
    await screen.findByRole('article', { name: 'Тайтл 1, русский' });
    await userEvent.click(box(1));
    await userEvent.type(screen.getByRole('textbox', { name: 'Текст: Тайтл 1, русский' }), '!');
    expect(box(1)).toBeDisabled();
    expect(picked()).toEqual([]);
  });
});
