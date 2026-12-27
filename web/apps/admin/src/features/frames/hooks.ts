import type { components } from '@anime-hub/api/admin';
import { useMutation, useMutationState, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi, ok } from '../../api';

export type FrameTest = components['schemas']['FrameTest'];
export type FrameMark = components['schemas']['FrameMark'];
export type FrameModelResult = components['schemas']['FrameModelResult'];

const KEY = ['admin', 'frames'] as const;
const MARK = [...KEY, 'mark'] as const;
/** Пока модели отвечают, смотрим, что прибавилось. */
const POLL_MS = 3000;

type State = { test: FrameTest | null };
type Marking = { frame: string; mark: FrameMark | null };

/** Последний набор кадров; `test: null` — ещё не собирали. */
export function useFrameTest() {
  return useQuery({
    queryKey: KEY,
    queryFn: async ({ signal }): Promise<State> => ({ test: (await adminApi.GET('/v1/admin/arena/frames', { signal })).data!.test ?? null }),
    refetchInterval: (q) => (q.state.data?.test?.running ? POLL_MS : false),
  });
}

function useStore() {
  const client = useQueryClient();
  return (test: FrameTest) => client.setQueryData<State>(KEY, { test });
}

export function useCreateFrameTest() {
  const store = useStore();
  return useMutation({ mutationFn: async () => ok(await adminApi.POST('/v1/admin/arena/frames')), onSuccess: store });
}

/** Отметки идут одной очередью: ответ несёт весь набор, и ранний ответ не должен прийти поверх позднего. */
export function useMarkFrame(id: number) {
  const store = useStore();
  return useMutation({
    mutationKey: MARK,
    scope: { id: 'frame-marks' },
    mutationFn: async ({ frame, mark }: Marking) => ok(await adminApi.PUT('/v1/admin/arena/frames/{id}/marks/{frame}', { params: { path: { id, frame } }, body: { mark } })),
    onSuccess: store,
  });
}

/** Отметки, которые ещё сохраняются: показываем их поверх сохранённых. */
export function usePendingMarks(): Map<string, FrameMark | null> {
  const pending = useMutationState({ filters: { mutationKey: MARK, status: 'pending' }, select: (m) => m.state.variables as Marking });
  return new Map(pending.map(({ frame, mark }) => [frame, mark]));
}

export function useAskFrames(id: number) {
  const store = useStore();
  return useMutation({
    mutationFn: async (models: string[]) => ok(await adminApi.POST('/v1/admin/arena/frames/{id}/ask', { params: { path: { id } }, body: { models } })),
    onSuccess: store,
  });
}
