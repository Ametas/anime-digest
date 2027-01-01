import { useSummary } from '../diary';
import { useEntitlements } from '../plan';

/** Название тарифа и сколько записей дневника занято; `limit: null` — без ограничения. Пока данных нет, полей нет. */
export function usePlanUse() {
  const plan = useEntitlements().data?.plan;
  const summary = useSummary().data;
  return { name: plan?.name, used: summary?.used, limit: summary?.limit ?? null };
}
