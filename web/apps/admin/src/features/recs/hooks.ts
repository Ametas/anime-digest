import { useMutation } from '@tanstack/react-query';
import { adminApi } from '../../api';

/** Офлайн-оценка подбора на дневнике администратора: считается несколько секунд, поэтому по кнопке, а не при открытии страницы. */
export function useEvaluate() {
  return useMutation({
    mutationFn: async () => {
      const { data, error } = await adminApi.GET('/v1/admin/recommendations/evaluation');
      if (!data) throw error ?? new Error('evaluation');
      return data;
    },
  });
}
