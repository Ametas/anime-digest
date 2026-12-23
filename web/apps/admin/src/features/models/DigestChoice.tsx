import { useTranslation } from '@anime-hub/i18n';
import { Select, SettingRow, toast } from '@anime-hub/ui';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import { adminApi } from '../../api';
import { connectionsKey, useConnections } from './hooks';

/** Выбор модели утреннего дайджеста: «по умолчанию» или одна из подключённых. */
export function DigestChoice({ models }: { models: string[] }) {
  const { t } = useTranslation('admin');
  const qc = useQueryClient();
  const q = useConnections();
  const set = useMutation({
    mutationFn: async (value: string) => {
      const result = await adminApi.PUT('/v1/admin/arena/digest-model', { body: { model: value === '@auto' ? null : value } });
      if (!result.data) throw new Error();
      return result.data;
    },
    onSuccess: (data) => qc.setQueryData(connectionsKey, data),
    onError: () => toast.error(t('arena.settings.failed')),
  });
  if (!q.data) return null;
  const selected = q.data.digest_model;
  const missing = selected && !models.includes(selected);
  return (
    <SettingRow title={t('llm.digest')} hint={t(missing ? 'llm.unavailable' : 'llm.digestHint')}>
      <Select label={t('llm.digest')} hideLabel disabled={set.isPending}
        options={[{ value: '@auto', label: t('llm.auto') }, ...(missing ? [selected] : []).concat(models).map((value) => ({ value, label: value }))]}
        value={selected ?? '@auto'} onValueChange={(v) => set.mutate(v)} />
    </SettingRow>
  );
}
