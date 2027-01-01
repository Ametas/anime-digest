import { type components, createSiteClient } from '@anime-hub/api/site';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import type { Language } from '@anime-hub/i18n';
import { PROFILE_KEY } from '../session';

const KEY = ['notify'] as const;

export type BotReach = components['schemas']['BotReach'];

/** Время уведомления, тариф на него и главное: дойдёт ли уведомление (`bot_reachable`). Перечитывается при возврате на вкладку: человек мог открыть бота. */
export function useNotifySettings() {
  return useQuery({
    queryKey: [...KEY, 'settings'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/notify/settings')).data!,
    refetchOnWindowFocus: 'always',
  });
}

/** Время уведомления числом минут до выхода (только Pro; остальным API отвечает отказом тарифа). */
export function usePutLead() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (leadMinutes: number) => (await createSiteClient().PUT('/v1/me/notify/settings', { body: { lead_minutes: leadMinutes } })).data!,
    onSuccess: (data) => queryClient.setQueryData([...KEY, 'settings'], data),
  });
}

/** Общие настройки: выключатель уведомлений, время дайджеста, тихие часы (то же, что в боте хаба). Сохраняется целиком, как требует API. */
export function usePutSettings() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationKey: ['me', 'settings'],
    scope: { id: 'me-settings' },
    mutationFn: async (body: components['schemas']['PutSettings']) => (await createSiteClient().PUT('/v1/me/settings', { body })).data!,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PROFILE_KEY }),
  });
}

/** Часовой пояс (IANA); язык и имя здесь не меняем. */
export function usePatchTimezone() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (timezone: string) => (await createSiteClient().PATCH('/v1/me', { body: { timezone } })).data!,
    onSuccess: () => queryClient.invalidateQueries({ queryKey: PROFILE_KEY }),
  });
}

export type Dubs = components['schemas']['Dubs'];

/** Язык сайта и русская озвучка. От них зависят названия, расписание, источники, карточки, плеер и тариф, поэтому перечитываем всё: меняют их редко. */
export function usePatchContent() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (body: { dubs: Dubs } | { language: Language }) => (await createSiteClient().PATCH('/v1/me', { body })).data!,
    onSuccess: () => queryClient.invalidateQueries(),
  });
}

/** Мои подписки на уведомления о сериях. */
export function useSubscriptions() {
  return useQuery({
    queryKey: [...KEY, 'subscriptions'],
    queryFn: async () => (await createSiteClient().GET('/v1/me/notify/subscriptions')).data!,
  });
}

export function useUnsubscribe() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: async (titleId: number) => { await createSiteClient().DELETE('/v1/me/notify/titles/{title_id}', { params: { path: { title_id: titleId } } }); },
    // снятая подписка меняет и список дневника с фильтром «С уведомлениями»
    onSuccess: () => Promise.all([
      queryClient.invalidateQueries({ queryKey: [...KEY, 'subscriptions'] }),
      queryClient.invalidateQueries({ queryKey: ['diary'], predicate: (q) => q.queryKey[1] === 'groups' || q.queryKey[1] === 'entries' }),
    ]),
  });
}
