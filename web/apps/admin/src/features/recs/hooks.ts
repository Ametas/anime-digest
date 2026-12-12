import { useMutation } from '@tanstack/react-query';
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
