import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

/** Режим редакции: ручной (автосбор выключен) или с автосбором и модерацией в Telegram. */
export type EditorialMode = 'manual' | 'moderated';

/** Возможные состояния версии публикации: от очереди до публикации, отказа или замены новой версией. */
export type EditorialState =
  | 'queued'
  | 'preparing'
  | 'ready'
  | 'testing'
  | 'tested'
  | 'reviewing'
  | 'waiting'
  | 'approved'
  | 'publishing'
  | 'published'
  | 'failed'
  | 'uncertain'
  | 'rejected'
  | 'superseded';

export interface EditorialSettings {
  /** `manual` выключает автосбор, `moderated` включает автосбор с модерацией. */
  mode: EditorialMode;
  /** Модель; `null` — только шаблон. */
  model: string | null;
  /** Автор; `null` — маскот дня. */
  author: string | null;
  /** Подсказка модели, до 1200 символов. */
  prompt: string;
}

export interface EditorialPost {
  id: number;
  revision: number;
  state: EditorialState;
  author: string;
  caption: string;
  /** День выпуска `YYYY-MM-DD` по Москве. */
  day: string;
  /** Тестовая сборка: в Telegram не публикуется. */
  test: boolean;
  /** Время создания версии в ISO UTC. */
  created_at: string;
  /** Текст написан моделью, а не шаблоном. */
  generated: boolean;
  message_id: number | null;
}

export interface EditorialStatus {
  settings: EditorialSettings;
  posts: EditorialPost[];
  models: string[];
  authors: string[];
}

export interface EditorialGenerate {
  /** День выпуска `YYYY-MM-DD`; `null` — сегодня по Москве. */
  day: string | null;
  /** `true` — тест без публикации; `false` — реальный черновик с модерацией, только на сегодня. */
  test: boolean;
}

export const EDITORIAL_PROMPT_LIMIT = 1200;

/** Ключ запроса состояния редакции; экспортирован для тестов адаптера. */
export const EDITORIAL_KEY = ['admin', 'editorial'] as const;
const EDITORIAL_MUTATION_KEY = [...EDITORIAL_KEY, 'mutate'] as const;
const EDITORIAL_SCOPE = { id: 'admin-editorial' };

/**
 * Временный адаптер редакции на `useQuery`/`useMutation`: контракт ещё генерирует оркестратор.
 * До интеграции запросы отклоняются; потом функции `fetchEditorial`, `saveEditorial`, `generateEditorial`
 * заменяются вызовами сгенерированного `adminApi` без изменения интерфейса хуков.
 */
export async function fetchEditorial(signal?: AbortSignal): Promise<EditorialStatus> {
  void signal;
  throw new Error('editorial adapter is not connected yet');
}

export async function saveEditorial(settings: EditorialSettings): Promise<EditorialStatus> {
  void settings;
  throw new Error('editorial adapter is not connected yet');
}

export async function generateEditorial(input: EditorialGenerate): Promise<EditorialStatus> {
  void input;
  throw new Error('editorial adapter is not connected yet');
}

/** Состояние редакции: настройки, все версии публикаций, доступные модели и авторы. */
export function useEditorial() {
  return useQuery({
    queryKey: EDITORIAL_KEY,
    queryFn: ({ signal }) => fetchEditorial(signal),
  });
}

/**
 * Общий шаг успеха мутаций редакции: сначала отменяем идущий GET, чтобы он не затёр ответ
 * подтверждённым снимком, затем записываем ответ мутации.
 */
async function applyEditorial(client: ReturnType<typeof useQueryClient>, data: EditorialStatus) {
  await client.cancelQueries({ queryKey: EDITORIAL_KEY });
  client.setQueryData(EDITORIAL_KEY, data);
}

/** Сохранение настроек редакции: ответ заменяет данные запроса; мутации редакции идут одной очередью, чтобы старый ответ не перезаписал новый. */
export function useSaveEditorial() {
  const client = useQueryClient();
  return useMutation({
    mutationKey: EDITORIAL_MUTATION_KEY,
    scope: EDITORIAL_SCOPE,
    mutationFn: saveEditorial,
    onSuccess: (data) => applyEditorial(client, data),
  });
}

/** Запуск сборки выпуска: тестовую (без публикации) или реальный черновик с модерацией. */
export function useGenerateEditorial() {
  const client = useQueryClient();
  return useMutation({
    mutationKey: EDITORIAL_MUTATION_KEY,
    scope: EDITORIAL_SCOPE,
    mutationFn: generateEditorial,
    onSuccess: (data) => applyEditorial(client, data),
  });
}
