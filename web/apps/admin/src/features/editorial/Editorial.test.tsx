import { ApiError } from '@anime-hub/api/admin';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { renderApp } from '../../test-utils';
import { RubricsScreen } from './RubricsScreen';
import { TopicsPanel } from './TopicsPanel';
import { NotePanel } from './NotePanel';
import { GeneratePanel, SettingsPanel } from './SettingsPanel';
import type { EditorialPost, EditorialSearch, EditorialStatus, EditorialTopic } from './useEditorial';

const BINGE = '/channel/rubrics?r=binge';
type Request = { params: { query: { rubric: string } } };
const fetchMock = vi.fn<(signal: AbortSignal) => Promise<EditorialStatus>>();
const saveMock = vi.fn<(s: EditorialStatus['settings']) => Promise<EditorialStatus>>();
const noteMock = vi.fn<(n: unknown) => Promise<EditorialStatus>>();
const generateMock = vi.fn<(g: { day: string | null; test: boolean; now?: boolean }) => Promise<EditorialStatus>>();

/** Рубрика, с которой должны уходить запросы. */
let rubricSeen = 'binge';
let topicsNow: EditorialTopic[] = [];
const historyMock = vi.fn<() => Promise<EditorialPost[]>>();
const titlesMock = vi.fn((query: { q: string; media: string }) => [{ title_id: 5, name: `Найдено: ${query.q}`, name_orig: 'X', kind: 'manga', year: 2020 }]);
let searchNow: EditorialSearch | null = null;
const topicsSeen: string[] = [];
const verdictMock = vi.fn<(id: number, approve: boolean) => void>();

vi.mock('../../api', () => ({
  adminApi: {
    GET: async (path: string, { params, signal }: Request & { signal: AbortSignal }) => {
      if (path === '/v1/admin/editorial/topics') {
        topicsSeen.push(params.query.rubric);
        return { data: { items: topicsNow, search: searchNow } };
      }
      if (path === '/v1/admin/channel/digest') return { data: { enabled: false, auto: false, publish_minute: 540, daily_state: 'published' } };
      if (path === '/v1/admin/editorial/schedule') throw new Error('offline');
      if (path === '/v1/admin/arena/connections') return { data: undefined };
      if (path === '/v1/admin/achievements/titles') return { data: titlesMock(params.query as never) };
      if (path === '/v1/admin/editorial/history') return { data: await historyMock() };
      expect(params.query.rubric).toBe(rubricSeen);
      expect(path).toBe('/v1/admin/editorial');
      return { data: await fetchMock(signal) };
    },
    PUT: async (path: string, { body, params }: { params: { query: { rubric: string }; path?: { id: number } }; body: EditorialStatus['settings'] & { approve: boolean } }) => {
      if (path === '/v1/admin/editorial/topics/{id}') {
        verdictMock(params.path!.id, body.approve);
        return { data: { items: topicsNow, search: searchNow } };
      }
      expect(path).toBe('/v1/admin/editorial');
      expect(params.query.rubric).toBe(rubricSeen);
      return { data: await saveMock(body) };
    },
    POST: async (path: string, { body, params }: Request & { body: { day: string | null; test: boolean; now?: boolean } } = {} as never) => {
      if (path === '/v1/admin/editorial/topics') return { data: { items: topicsNow, search: searchNow } };
      if (path === '/v1/admin/editorial/note') return { data: await noteMock(body) };
      expect(path).toBe('/v1/admin/editorial/generate');
      expect(params.query.rubric).toBe(rubricSeen);
      return { data: await generateMock(body) };
    },
  },
}));

const base: EditorialStatus = {
  rubric: 'binge', collect_minute: 780,
  settings: { mode: 'moderated', model: null, author: null, prompt: 'Тёплый тон', weekdays: [6], publish_minute: 960 },
  models: ['deepseek/chat', 'gpt/mini'],
  authors: ['Ая', 'Юки'],
  posts: [],
};

const post = (extra: Partial<EditorialPost>): EditorialPost => ({
  rubric: 'binge', id: 1, revision: 1, state: 'waiting', author: 'Ая', caption: 'Доброе утро', day: '2026-12-21',
  test: false, created_at: '2026-12-21T10:00:00Z', generated: true, message_id: null, reason: null, model: null, elapsed: null, removable: false, publishable: false, deletable: false, deleted: false, removal: null, ...extra,
});

beforeEach(() => {
  rubricSeen = 'binge';
  vi.clearAllMocks();
  searchNow = null;
});

afterEach(() => vi.unstubAllGlobals());

describe('настройки редакции', () => {
  it('сохраняет модель, автора и подсказку, а расписание показывает и не трогает', async () => {
    saveMock.mockResolvedValue({ ...base, settings: { ...base.settings, model: 'deepseek/chat', author: 'Юки', prompt: 'Короче' } });
    await renderApp(<SettingsPanel onSchedule={() => {}} data={base} />);
    expect(screen.getByText('Выходит: сб в 16:00 МСК')).toBeInTheDocument();
    expect(screen.getByText(/С 13:00 ищем материал/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('combobox', { name: 'Модель' }));
    await userEvent.click(await screen.findByRole('option', { name: 'deepseek/chat' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Автор' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Юки' }));
    const prompt = screen.getByRole('textbox', { name: 'Подсказка модели' });
    expect(prompt).toHaveAttribute('maxlength', '1200');
    await userEvent.clear(prompt);
    await userEvent.type(prompt, 'Короче');
    await userEvent.click(screen.getByRole('button', { name: 'Сохранить настройки' }));
    expect(saveMock).toHaveBeenCalledWith({ mode: 'moderated', model: 'deepseek/chat', author: 'Юки', prompt: 'Короче', weekdays: [6], publish_minute: 960 });
  });

  it('возвращает пустые модель и автора как null (шаблон и маскот дня)', async () => {
    saveMock.mockResolvedValue(base);
    await renderApp(<SettingsPanel onSchedule={() => {}} data={{ ...base, settings: { ...base.settings, model: 'gpt/mini', author: 'Ая' } }} />);
    await userEvent.click(screen.getByRole('combobox', { name: 'Модель' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Только шаблон (без модели)' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Автор' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Маскот дня' }));
    await userEvent.click(screen.getByRole('button', { name: 'Сохранить настройки' }));
    expect(saveMock).toHaveBeenCalledWith({ mode: 'moderated', model: null, author: null, prompt: 'Тёплый тон', weekdays: [6], publish_minute: 960 });
  });
});

describe('когда выходит рубрика', () => {
  it('без одобрения предупреждает, что пост выйдет сам; выключенная говорит об этом; кнопка ведёт в расписание', async () => {
    const open = vi.fn();
    const view = await renderApp(<SettingsPanel onSchedule={open} data={{ ...base, settings: { ...base.settings, mode: 'auto', weekdays: [2, 6] } }} />);
    expect(screen.getByText('Выходит: вт, сб в 16:00 МСК')).toBeInTheDocument();
    expect(screen.getByText(/выйдет в 16:00 сам/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Изменить расписание' }));
    expect(open).toHaveBeenCalled();
    view.unmount();
    await renderApp(<SettingsPanel onSchedule={open} data={{ ...base, settings: { ...base.settings, weekdays: [] } }} />);
    expect(screen.getByText('По расписанию не выходит')).toBeInTheDocument();
  });
});

describe('рубрики', () => {
  it('переключатель канала меняет набор рубрик', async () => {
    await renderApp(<RubricsScreen />, BINGE);
    await userEvent.click(await screen.findByRole('radio', { name: 'Манга' }));
    await userEvent.click(screen.getByRole('combobox', { name: 'Рубрика' }));
    expect((await screen.findAllByRole('option')).map((o) => o.textContent)).toEqual(['После финала', 'Особенности тайтлов', 'За пределами популярного', 'Мысли вслух', 'Что почитать на выходных', 'Манга под микроскопом', 'Итоги и реакции', 'Новости', 'Новые главы', 'Свой пост']);
  });

  it('у каждой рубрики своё объяснение пустой выборки', async () => {
    rubricSeen = 'weekend';
    generateMock.mockRejectedValueOnce(new ApiError(409, 'Conflict', undefined, undefined, 'conflict'));
    await renderApp(<GeneratePanel rubric="weekend" model="deepseek/chat" />);
    expect(screen.queryByText(/пример на завершённом сезоне/)).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/Ни по одной теме/);
  });

  it('переключатель загружает настройки выбранной рубрики', async () => {
    fetchMock.mockResolvedValue(base);
    await renderApp(<RubricsScreen />, BINGE);
    await screen.findByRole('heading', { name: 'Теперь можно смотреть залпом' });
    rubricSeen = 'focus';
    fetchMock.mockResolvedValue({ ...base, rubric: 'focus', settings: { ...base.settings, publish_minute: 1140 } });
    await userEvent.click(screen.getByRole('combobox', { name: 'Рубрика' }));
    await userEvent.click(await screen.findByRole('option', { name: 'В фокусе недели' }));
    expect(await screen.findByRole('heading', { name: 'В фокусе недели' })).toBeInTheDocument();
    expect(screen.getByText(/в 19:00 МСК/)).toBeInTheDocument();
  });
});

describe('свой пост', () => {
  const data: EditorialStatus = { ...base, rubric: 'note' };
  const text = 'Фон рисовали вручную почти два года.';

  it('тест оставляет форму, черновик её очищает', async () => {
    noteMock.mockResolvedValue(data);
    await renderApp(<NotePanel channel="anime" data={data} />);
    const field = screen.getByRole('textbox', { name: 'Текст поста' });
    await userEvent.type(screen.getByRole('textbox', { name: 'Заголовок' }), 'Дождь');
    await userEvent.type(field, text);
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    const body = { channel: 'anime', section: 'details', headline: 'Дождь', text, source: null, voice: false, author: null, title_id: null };
    expect(noteMock).toHaveBeenLastCalledWith({ ...body, test: true });
    expect(field).toHaveValue(text);
    await userEvent.click(screen.getByRole('button', { name: 'Собрать черновик для модерации' }));
    expect(noteMock).toHaveBeenLastCalledWith({ ...body, test: false });
    expect(field).toHaveValue('');
  });

  it('не отправляет пустой черновик и предупреждает о пересказе без модели', async () => {
    await renderApp(<NotePanel channel="anime" data={data} />);
    await userEvent.click(screen.getByRole('button', { name: 'Собрать черновик для модерации' }));
    expect(noteMock).not.toHaveBeenCalled();
    await userEvent.click(screen.getByRole('switch', { name: 'Пересказать голосом маскота' }));
    expect(screen.getByRole('textbox', { name: 'Заметки с фактами' })).toBeInTheDocument();
    expect(screen.getByRole('alert')).toHaveTextContent(/Модель не выбрана/);
  });

  it('в канал манги прикрепляется манга', async () => {
    noteMock.mockResolvedValue({ ...base, rubric: 'manga_note' });
    await renderApp(<NotePanel channel="manga" data={{ ...base, rubric: 'manga_note' }} />);
    await userEvent.type(screen.getByRole('textbox', { name: 'Найти тайтл в каталоге' }), 'Берс');
    await userEvent.click(await screen.findByRole('button', { name: 'Прикрепить' }));
    expect(titlesMock).toHaveBeenLastCalledWith({ q: 'Берс', media: 'manga' });
    await userEvent.type(screen.getByRole('textbox', { name: 'Заголовок' }), 'Финал');
    await userEvent.type(screen.getByRole('textbox', { name: 'Текст поста' }), text);
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    expect(noteMock).toHaveBeenLastCalledWith(expect.objectContaining({ channel: 'manga', title_id: 5 }));
  });

  it.each(['note', 'manga_note'] as const)('в настройках нет расписания: %s', async (rubric) => {
    await renderApp(<SettingsPanel onSchedule={() => {}} data={{ ...base, rubric }} />);
    expect(screen.queryByRole('button', { name: 'Изменить расписание' })).toBeNull();
    expect(screen.getByRole('combobox', { name: 'Модель' })).toBeInTheDocument();
  });
});

describe('темы «Мыслей вслух»', () => {
  const data: EditorialStatus = { ...base, rubric: 'thoughts', settings: { ...base.settings, model: 'gpt/mini' } };
  const topic = (id: number, state = 'proposed'): EditorialTopic => ({ id, rubric: 'thoughts', question: `Тема ${id}?`, angle: 'Спор', options: ['Да', 'Нет'], state, facts: [], source: null, title_id: null });

  it('у канала манги тот же экран тем со своим запасом', async () => {
    topicsNow = [topic(1)];
    await renderApp(<TopicsPanel data={{ ...data, rubric: 'manga_thoughts' }} />);
    expect(await screen.findByText('Тема 1?')).toBeInTheDocument();
    expect(screen.getByText(/Темы предлагает модель. Одобренные ждут/)).toBeInTheDocument();
    expect(topicsSeen.at(-1)).toBe('manga_thoughts');
  });

  it('владелец берёт или отклоняет тему, одобренную можно только отклонить', async () => {
    topicsNow = [topic(1, 'approved'), topic(2)];
    await renderApp(<TopicsPanel data={data} />);
    expect(await screen.findByText('одобрена')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Взять тему: Тема 1?' })).toBeNull();
    topicsNow = [topic(1, 'approved'), topic(2, 'approved')];
    await userEvent.click(screen.getByRole('button', { name: 'Взять тему: Тема 2?' }));
    expect(verdictMock).toHaveBeenLastCalledWith(2, true);
    expect(await screen.findAllByText('одобрена')).toHaveLength(2);
    topicsNow = [topic(2, 'approved')];
    await userEvent.click(screen.getByRole('button', { name: 'Отклонить тему: Тема 1?' }));
    expect(verdictMock).toHaveBeenLastCalledWith(1, false);
    await vi.waitFor(() => expect(screen.queryByText('Тема 1?')).toBeNull());
  });

  it('после просьбы ждёт новые темы, а без модели просить нельзя', async () => {
    topicsNow = [];
    const view = await renderApp(<TopicsPanel data={data} />);
    await screen.findByText('Свободных тем нет');
    searchNow = { state: 'queued', current: null, found: 0, checked: [], updated_at: '2026-12-22T10:00:00Z', trouble: null, source_error: null };
    await userEvent.click(screen.getByRole('button', { name: 'Предложить ещё' }));
    expect(await screen.findByText(/поиск вот-вот начнётся/)).toBeInTheDocument();
    view.unmount();
    searchNow = null;
    await renderApp(<TopicsPanel data={{ ...data, settings: base.settings }} />);
    expect(screen.getByRole('button', { name: 'Предложить ещё' })).toBeDisabled();
    expect(screen.getByRole('alert')).toHaveTextContent(/Модель не выбрана/);
  });

  it('видно, что изучается сейчас, что проверено и почему ничего не нашлось', async () => {
    topicsNow = [];
    const checked = [{ name: 'Pop Team Epic', verdict: 'few_facts' as const }, { name: 'Принцесса', verdict: 'no_text' as const }];
    const search = { current: null, found: 0, checked, updated_at: '2026-12-22T10:00:00Z', trouble: null, source_error: null };
    searchNow = { ...search, state: 'running', current: 'Стальной алхимик' };
    const view = await renderApp(<TopicsPanel data={{ ...data, rubric: 'details' }} />);
    expect(await screen.findByText(/Изучаю: Стальной алхимик. Проверено: 2, подошло: 0/)).toBeInTheDocument();
    view.unmount();
    searchNow = { ...search, state: 'done' };
    await renderApp(<TopicsPanel data={{ ...data, rubric: 'details' }} />);
    expect(await screen.findByText(/Подходящего не нашлось/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Что проверено' }));
    expect(screen.getByText('Pop Team Epic: меньше трёх подтверждённых фактов')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Предложить ещё' })).toBeEnabled();
  });

  it('сбой называет модель, шаг и ответ поставщика', async () => {
    topicsNow = [];
    searchNow = { state: 'model', current: null, found: 0, checked: [], updated_at: '2026-12-22T10:00:00Z', source_error: null,
      trouble: { step: 'choosing', model: 'deepseek/chat', cause: 'failed', detail: 'deepseek answered 402: no balance' } };
    await renderApp(<TopicsPanel data={{ ...data, rubric: 'details' }} />);
    expect(await screen.findByText(/deepseek\/chat не ответила, когда выбирала историю/)).toBeInTheDocument();
    expect(screen.getByText('deepseek answered 402: no balance')).toBeInTheDocument();
  });

  it('модель для чтения выбирается только там, где читают источники', async () => {
    saveMock.mockResolvedValue({ ...base, rubric: 'details' });
    rubricSeen = 'details';
    const view = await renderApp(<SettingsPanel onSchedule={() => {}} data={{ ...base, rubric: 'details' }} />);
    await userEvent.click(await screen.findByRole('combobox', { name: 'Модель для чтения источников' }));
    await userEvent.click(await screen.findByRole('option', { name: 'gpt/mini' }));
    await userEvent.click(screen.getByRole('button', { name: 'Сохранить настройки' }));
    await vi.waitFor(() => expect(saveMock).toHaveBeenCalledWith(expect.objectContaining({ reader: 'gpt/mini', model: null })));
    view.unmount();
    await renderApp(<SettingsPanel onSchedule={() => {}} data={base} />);
    await screen.findByRole('combobox', { name: 'Модель' });
    expect(screen.queryByRole('combobox', { name: 'Модель для чтения источников' })).toBeNull();
  });

  it('у темы по статье видны факты, цитаты и источник', async () => {
    topicsNow = [{ ...topic(3), rubric: 'microscope', options: [], facts: [{ fact: 'Кадров меньше', quote: 'fewer frames' }], source: 'https://source.example/a' }];
    await renderApp(<TopicsPanel data={{ ...data, rubric: 'microscope' }} />);
    // свёрнуто: факты не раздувают список, а решение доступно сразу
    const row = await screen.findByRole('button', { name: /^Тема 3\?/ });
    expect(screen.queryByText('Кадров меньше')).toBeNull();
    expect(screen.getByRole('button', { name: 'Взять тему: Тема 3?' })).toBeInTheDocument();
    await userEvent.click(row);
    const facts = await screen.findByRole('list', { name: 'Факты с цитатами' });
    expect(facts).toHaveTextContent('Кадров меньше');
    expect(facts).toHaveTextContent('fewer frames');
    expect(screen.getByRole('link', { name: /Открыть статью/ })).toHaveAttribute('href', 'https://source.example/a');
    expect(topicsSeen.at(-1)).toBe('microscope');
  });
});

describe('сборка выпуска', () => {
  it('по умолчанию шлёт тест без публикации и без даты', async () => {
    generateMock.mockResolvedValue(base);
    await renderApp(<GeneratePanel rubric="binge" model="deepseek/chat" />);
    expect(screen.getByRole('radio', { name: 'Тест' })).toBeChecked();
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    expect(generateMock).toHaveBeenCalledWith({ day: null, test: true, now: false });
  });

  it('предлагает очистить дату при пустой выборке и убирает подсказку после изменения', async () => {
    generateMock.mockRejectedValueOnce(new ApiError(409, 'Conflict', undefined, undefined, 'conflict'));
    await renderApp(<GeneratePanel rubric="binge" model="deepseek/chat" />);
    const day = screen.getByLabelText('Дата по Москве');
    await userEvent.type(day, '2026-01-02');
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/Очистите дату/);
    await userEvent.clear(day);
    expect(screen.queryByRole('alert')).toBeNull();
  });

  it('показывает отдельную причину для повторного черновика', async () => {
    generateMock.mockRejectedValueOnce(new ApiError(409, 'Conflict', undefined, undefined, 'editorial_already_exists'));
    await renderApp(<GeneratePanel rubric="binge" model="deepseek/chat" />);
    await userEvent.click(screen.getByRole('radio', { name: 'На одобрение' }));
    await userEvent.click(screen.getByRole('button', { name: 'Собрать черновик для модерации' }));
    expect(await screen.findByText(/Выпуск на сегодня уже создан/)).toBeInTheDocument();
  });

  it('явно различает реальный черновик только на сегодня и сбрасывает тестовую дату', async () => {
    generateMock.mockResolvedValue(base);
    await renderApp(<GeneratePanel rubric="binge" model="deepseek/chat" />);
    await userEvent.type(screen.getByLabelText('Дата по Москве'), '2026-01-02');
    await userEvent.click(screen.getByRole('radio', { name: 'На одобрение' }));
    expect(screen.getByRole('status')).toHaveTextContent(/Черновик за сегодня/);
    expect(screen.queryByLabelText('Дата по Москве')).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Собрать черновик для модерации' }));
    expect(generateMock).toHaveBeenCalledWith({ day: null, test: false, now: false });
  });
});

it('публикует сразу в канал только после второго нажатия', async () => {
  generateMock.mockResolvedValue(base);
  await renderApp(<GeneratePanel rubric="binge" model="deepseek/chat" />);
  await userEvent.click(screen.getByRole('radio', { name: 'Сразу в канал' }));
  await userEvent.click(screen.getByRole('button', { name: 'Собрать и опубликовать' }));
  expect(generateMock).not.toHaveBeenCalled();
  await userEvent.click(screen.getByRole('button', { name: 'Точно опубликовать в канале?' }));
  expect(generateMock).toHaveBeenCalledWith({ day: null, test: false, now: true });
});

describe('раздел редакции', () => {
  it('сообщает об ошибке загрузки', async () => {
    fetchMock.mockRejectedValue(new Error('offline'));
    await renderApp(<RubricsScreen />, BINGE);
    expect(await screen.findByRole('alert')).toHaveTextContent('Не удалось выполнить запрос редакции');
  });

  it('несохранённая подсказка не пропадает, пока смотрят выпуски, а собранный выпуск виден без перезагрузки', async () => {
    fetchMock.mockResolvedValue(base);
    generateMock.mockImplementation(async () => {
      const next = { ...base, posts: [post({ state: 'tested', test: true })] };
      fetchMock.mockResolvedValue(next);
      return next;
    });
    await renderApp(<RubricsScreen />, BINGE);
    await userEvent.type(await screen.findByRole('textbox', { name: 'Подсказка модели' }), '!');
    await userEvent.click(screen.getByRole('button', { name: 'Собрать тест' }));
    await userEvent.click(screen.getByRole('tab', { name: 'Выпуски' }));
    expect(await screen.findByText('тест готов')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('tab', { name: 'Как пишется' }));
    expect(screen.getByRole('textbox', { name: 'Подсказка модели' })).toHaveValue('Тёплый тон!');
  });

  it('у рубрики с запасом первой открыта вкладка тем', async () => {
    rubricSeen = 'thoughts';
    topicsNow = [];
    fetchMock.mockResolvedValue({ ...base, rubric: 'thoughts' });
    await renderApp(<RubricsScreen />, '/channel/rubrics?r=thoughts');
    expect(await screen.findByRole('tab', { selected: true })).toHaveTextContent('Темы');
    // без модели тем не найти: кнопка рядом ведёт туда, где её выбирают
    await userEvent.click(await screen.findByRole('button', { name: 'Выбрать модель' }));
    expect(screen.getByRole('tab', { selected: true })).toHaveTextContent('Как пишется');
  });
});

it('сборка предупреждает о несохранённых настройках и о рубрике без модели', async () => {
  fetchMock.mockResolvedValue(base);
  saveMock.mockResolvedValue({ ...base, settings: { ...base.settings, model: 'gpt/mini' } });
  await renderApp(<RubricsScreen />, BINGE);
  expect(await screen.findByText('У этой рубрики модель не выбрана: текст будет запасным.')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('combobox', { name: 'Модель' }));
  await userEvent.click(await screen.findByRole('option', { name: 'gpt/mini' }));
  expect(screen.getByText(/Сборка возьмёт прежние/)).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Сохранить настройки' }));
  expect(await screen.findByText(/Текст напишет gpt\/mini/)).toBeInTheDocument();
  expect(screen.queryByText(/Сборка возьмёт прежние/)).toBeNull();
});

it('утренний дайджест открывается в редакции, история показывает только его', async () => {
  fetchMock.mockResolvedValue(base);
  historyMock.mockResolvedValue([
    post({ rubric: null, id: 1, state: 'published', message_id: 9, caption: 'Утро' }),
    post({ rubric: 'news', id: 2, state: 'published', caption: 'Новость' }),
  ]);
  await renderApp(<RubricsScreen />, BINGE);
  await userEvent.click(await screen.findByRole('combobox', { name: 'Рубрика' }));
  await userEvent.click(await screen.findByRole('option', { name: 'Утренний дайджест' }));
  expect(await screen.findByRole('button', { name: 'Обновить список серий' })).toBeInTheDocument();
  await screen.findByRole('table');
  expect(screen.getAllByRole('row')).toHaveLength(2);
});
