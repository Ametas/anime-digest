import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Что оценивать: словарь тегов и, если задано, ограничение каталога тайтлами, размеченными прогоном этой версии (сравнение словарей на одной выборке). */
export type EvaluationScope = { vocab: 'v2' | 'v3'; onlyTaggedIn?: 'v3' };

/** Офлайн-оценка подбора на дневнике администратора: считается несколько секунд, поэтому по кнопке, а не при открытии страницы. */
export function useEvaluate() {
  return useMutation({
    mutationFn: async (scope: EvaluationScope) => {
      const query = scope.vocab === 'v2' && !scope.onlyTaggedIn ? {} : { vocab: scope.vocab, ...(scope.onlyTaggedIn ? { only_tagged_in: scope.onlyTaggedIn } : {}) };
      const { data, error } = await adminApi.GET('/v1/admin/recommendations/evaluation', { params: { query } });
      if (!data) throw error ?? new Error('evaluation');
      return data;
    },
  });
}

const CO_WATCH = ['admin', 'recs', 'co-watch'] as const;

/** «С этим смотрят» (пилот): сколько тайтлов дневника получили списки похожих Shikimori. Пока идёт загрузка, обновляется каждые три секунды. */
export function useCoWatch() {
  return useQuery({
    queryKey: CO_WATCH,
    queryFn: async ({ signal }) => (await adminApi.GET('/v1/admin/recommendations/co-watch', { signal })).data!,
    refetchInterval: (q) => (q.state.data?.running ? 3000 : false),
  });
}

/** Запуск загрузки списков: ответ — состояние сразу после запуска. */
export function useStartCoWatch() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: async () => {
      const { data, error } = await adminApi.POST('/v1/admin/recommendations/co-watch');
      if (!data) throw error ?? new Error('co-watch');
      return data;
    },
    onSuccess: (data) => client.setQueryData(CO_WATCH, data),
  });
}
