import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { renderApp } from '../../test-utils';
import { EditorialScreen } from './EditorialScreen';
import { PostsPanel } from './PostsPanel';
import { GeneratePanel, SettingsPanel } from './SettingsPanel';
import type { EditorialPost, EditorialStatus } from './useEditorial';

const fetchMock = vi.fn<() => Promise<EditorialStatus>>();
const saveMock = vi.fn<(s: EditorialStatus['settings']) => Promise<EditorialStatus>>();
const generateMock = vi.fn<(g: { day: string | null; test: boolean }) => Promise<EditorialStatus>>();

vi.mock('./useEditorial', async (importOriginal) => {
  const mod = await importOriginal<typeof import('./useEditorial')>();
  const { useMutation, useQuery, useQueryClient } = await import('@tanstack/react-query');
  const useEditorial = () => useQuery({ queryKey: ['admin', 'editorial'], queryFn: fetchMock });
  // как в адаптере: общая очередь и ответ мутации заменяет данные запроса
  const mutationKey = ['admin', 'editorial', 'mutate'];
  const scope = { id: 'admin-editorial' };
  const useSaveEditorial = () => {
    const client = useQueryClient();
    return useMutation({ mutationKey, scope, mutationFn: async (v: EditorialStatus['settings']) => saveMock(v), onSuccess: (data) => client.setQueryData(['admin', 'editorial'], data) });
  };
  const useGenerateEditorial = () => {
    const client = useQueryClient();
    return useMutation({ mutationKey, scope, mutationFn: async (v: { day: string | null; test: boolean }) => generateMock(v), onSuccess: (data) => client.setQueryData(['admin', 'editorial'], data) });
  };
  return { ...mod, useEditorial, useSaveEditorial, useGenerateEditorial };
});

const base: EditorialStatus = {
  settings: { mode: 'moderated', model: null, author: null, prompt: 'Тёплый тон' },
  models: ['deepseek/chat', 'gpt/mini'],
  authors: ['Ая', 'Юки'],
  posts: [],
};

const post = (extra: Partial<EditorialPost>): EditorialPost => ({
  id: 1, revision: 1, state: 'waiting', author: 'Ая', caption: 'Доброе утро', day: '2026-12-21',
  test: false, created_at: '2026-12-21T10:00:00Z', generated: true, message_id: null, ...extra,
});

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => vi.unstubAllGlobals());

describe('настройки редакции', () => {
  it('сохраняет режим, модель, автора и подсказку и показывает правила автосбора', async () => {
    saveMock.mockResolvedValue({ ...base, settings: { mode: 'manual', model: 'deepseek/chat', author: 'Юки', prompt: 'Короче' } });
    await renderApp(<SettingsPanel data={base} />);
    expect(screen.getByText(/13:00 МСК/)).toBeInTheDocument();
    expect(screen.getByText(/с 16:00 МСК/)).toBeInTheDocument();
    expect(screen.getByText(/Без одобрения администратором в Telegram ничего не публикуется/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('combobox', { name: 'Режим' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Вручную (автосбор выключен)' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Модель' }));
    await userEvent.click(await screen.findByRole('option', { name: 'deepseek/chat' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Автор' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Юки' }));
    const prompt = screen.getByRole('textbox', { name: 'Подсказка модели' });
    expect(prompt).toHaveAttribute('maxlength', '1200');
    await userEvent.clear(prompt);
    await userEvent.type(prompt, 'Короче');
    await userEvent.click(screen.getByRole('button', { name: 'Сохранить настройки' }));
    expect(saveMock).toHaveBeenCalledWith({ mode: 'manual', model: 'deepseek/chat', author: 'Юки', prompt: 'Короче' });
  });

  it('возвращает пустые модель и автора как null (шаблон и маскот дня)', async () => {
    saveMock.mockResolvedValue(base);
    await renderApp(<SettingsPanel data={{ ...base, settings: { ...base.settings, model: 'gpt/mini', author: 'Ая' } }} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Модель' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Только шаблон (без модели)' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Автор' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Маскот дня' }));
    await userEvent.click(screen.getByRole('button', { name: 'Сохранить настройки' }));
    expect(saveMock).toHaveBeenCalledWith({ mode: 'moderated', model: null, author: null, prompt: 'Тёплый тон' });
  });
});

describe('сборка выпуска', () => {
  it('по умолчанию шлёт тест без публикации и без даты', async () => {
    generateMock.mockResolvedValue(base);
    await renderApp(<GeneratePanel />);
    expect(screen.getByRole('switch', { name: 'Тестовая сборка без публикации' })).toBeChecked();
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    expect(generateMock).toHaveBeenCalledWith({ day: null, test: true });
  });

  it('в тесте передаёт выбранный день, а реальный черновик отправляет без даты', async () => {
    generateMock.mockResolvedValue(base);
    await renderApp(<GeneratePanel />);
    fireEvent.change(screen.getByLabelText('Дата по Москве'), { target: { value: '2026-12-21' } });
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    expect(generateMock).toHaveBeenCalledWith({ day: '2026-12-21', test: true });
    generateMock.mockClear();
    await userEvent.click(screen.getByRole('switch', { name: 'Тестовая сборка без публикации' }));
    expect(screen.getByRole('alert')).toHaveTextContent(/только на сегодняшний день/);
    expect(screen.queryByLabelText('Дата по Москве')).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Собрать черновик для модерации' }));
    expect(generateMock).toHaveBeenCalledWith({ day: null, test: false });
  });
});

describe('история публикаций', () => {
  it('показывает очередь отдельно от всей истории, помечает замену и открывает текст версии', async () => {
    fetchMock.mockResolvedValue({
      ...base,
      posts: [
        post({ id: 3, revision: 1, state: 'waiting', caption: 'Ждёт одобрения', created_at: '2026-12-21T11:00:00Z' }),
        post({ id: 2, revision: 2, state: 'published', caption: 'Вторая версия', message_id: 77 }),
        post({ id: 1, revision: 1, state: 'superseded', caption: 'Первая версия', generated: false, test: true, created_at: '2026-12-20T10:00:00Z' }),
      ],
    });
    await renderApp(<PostsPanel />);
    const queueTable = await screen.findByRole('table', { name: 'Очередь' });
    expect(within(queueTable).getAllByRole('row')).toHaveLength(2);
    expect(queueTable).toHaveTextContent('ждёт одобрения');
    expect(queueTable).not.toHaveTextContent('опубликована');
    expect(queueTable).not.toHaveTextContent('заменена новой версией');
    expect(screen.getByRole('tab', { name: /Вся история/ })).toHaveTextContent('3');
    await userEvent.click(screen.getByRole('tab', { name: /Вся история/ }));
    const table = await screen.findByRole('table', { name: 'История публикаций' });
    expect(within(table).getByText('Версия')).toBeInTheDocument();
    expect(within(table).getAllByRole('row')).toHaveLength(4);
    const current = within(table).getAllByRole('row').find((row) => row.textContent?.includes('опубликована'))!;
    expect(current).toHaveTextContent('в2');
    expect(current).not.toHaveTextContent('заменена новой версией');
    const superseded = within(table).getAllByRole('row').find((row) => row.textContent?.includes('заменена новой версией'))!;
    expect(superseded).toHaveTextContent('тест');
    await userEvent.click(within(superseded).getByRole('button'));
    const sheet = await screen.findByRole('dialog');
    expect(sheet).toHaveTextContent('Первая версия');
    expect(sheet).toHaveTextContent('шаблон');
    expect(sheet).toHaveTextContent('заменена новой версией');
  });

  it('открывает текст готовой тестовой версии во вкладке всей истории', async () => {
    fetchMock.mockResolvedValue({
      ...base,
      posts: [post({ id: 7, state: 'tested', test: true, caption: 'Тестовый текст выпуска', author: 'Юки' })],
    });
    await renderApp(<PostsPanel />);
    expect(await screen.findByText('Очередь пуста')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: /Вся история/ }));
    const table = await screen.findByRole('table', { name: 'История публикаций' });
    const row = within(table).getAllByRole('row').find((r) => r.textContent?.includes('тест готов'))!;
    expect(row).toHaveTextContent('тест');
    await userEvent.click(within(row).getByRole('button'));
    const sheet = await screen.findByRole('dialog');
    expect(sheet).toHaveTextContent('Тестовый текст выпуска');
    expect(sheet).toHaveTextContent('Автор: Юки');
  });

  it('не показывает версию в очереди, пока она завершена или заменена', async () => {
    fetchMock.mockResolvedValue({ ...base, posts: [post({ id: 1, state: 'superseded' })] });
    await renderApp(<PostsPanel />);
    await screen.findByRole('tab', { name: /Вся история/ });
    expect(screen.getByText('Очередь пуста')).toBeInTheDocument();
  });

  it('по кнопке «Обновить» перечитывает статус редакции и показывает новый результат', async () => {
    fetchMock.mockResolvedValueOnce({ ...base, posts: [post({ id: 1, state: 'waiting', caption: 'Ждёт' })] });
    fetchMock.mockResolvedValueOnce({ ...base, posts: [post({ id: 1, state: 'published', caption: 'Опубликовано', message_id: 91 })] });
    await renderApp(<PostsPanel />);
    const queueTable = await screen.findByRole('table', { name: 'Очередь' });
    expect(queueTable).toHaveTextContent('ждёт одобрения');
    await userEvent.click(screen.getByRole('button', { name: 'Обновить' }));
    await waitFor(() => expect(screen.getByText('Очередь пуста')).toBeInTheDocument());
    expect(fetchMock).toHaveBeenCalledTimes(2);
    await userEvent.click(screen.getByRole('tab', { name: /Вся история/ }));
    expect(await screen.findByRole('table', { name: 'История публикаций' })).toHaveTextContent('опубликована');
  });

  it('для пустой истории показывает пустое состояние', async () => {
    fetchMock.mockResolvedValue(base);
    await renderApp(<PostsPanel />);
    expect(await screen.findByText('Публикаций ещё не было')).toBeInTheDocument();
  });
});

describe('раздел редакции', () => {
  it('показывает панели настроек, сборки и истории и сообщает об ошибке загрузки', async () => {
    fetchMock.mockRejectedValue(new Error('offline'));
    await renderApp(<EditorialScreen />);
    expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось выполнить запрос редакции');
  });

  it('при загруженном состоянии показывает все три панели', async () => {
    fetchMock.mockResolvedValue(base);
    await renderApp(<EditorialScreen />);
    expect(await screen.findByRole('heading', { name: 'Теперь можно смотреть залпом' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Сборка выпуска' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'История публикаций' })).toBeInTheDocument();
  });
});

describe('адаптер редакции', () => {
  it('передаёт signal из queryFn в запрос состояния редакции', async () => {
    const { QueryClient, QueryClientProvider, useQuery } = await import('@tanstack/react-query');
    const { renderHook } = await import('@testing-library/react');
    const { createElement } = await import('react');
    const client = new QueryClient({ defaultOptions: { queries: { retry: false } } });
    const key = ['admin', 'editorial'];
    let signal: AbortSignal | undefined;
    const queryFn = ({ signal: s }: { signal: AbortSignal }) => { signal = s; return new Promise<EditorialStatus>(() => {}); };
    const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client }, children);
    renderHook(() => useQuery({ queryKey: key, queryFn }), { wrapper });
    await waitFor(() => expect(signal).toBeInstanceOf(AbortSignal));
    expect(signal?.aborted).toBe(false);
    await client.cancelQueries({ queryKey: key });
    expect(signal?.aborted).toBe(true);
  });
});
