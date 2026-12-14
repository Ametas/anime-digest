import { createSiteClient } from '@anime-hub/api/site';
import { useQuery } from '@tanstack/react-query';

/** Коллекция за всё время не зависит от скользящих периодов статистики. */
export function useAchievements() {
  return useQuery({
    queryKey: ['achievements', 'mine'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/achievements')).data!,
  });
}
