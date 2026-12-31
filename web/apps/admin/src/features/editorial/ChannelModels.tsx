import { useTranslation } from '@anime-hub/i18n';
import { Button, Panel, Select, SettingRow, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { DigestChoice } from '../models';
import { Cluster } from '../../shared/Cluster';
import type { ChannelSchedule } from './schedule/plan';
import { useSaveSchedule, useSchedule } from './schedule/useSchedule';
import type { Channel } from './useEditorial';

const NONE = '__none__';
const MIXED = '';

/** Модель всех рубрик канала разом. У рубрик бывают свои: выбор сначала показываем, а перезаписываем их отдельной кнопкой. */
function ChannelModel({ channel, schedule }: { channel: Channel; schedule: ChannelSchedule }) {
  const { t } = useTranslation('admin');
  const save = useSaveSchedule(channel);
  const [draft, setDraft] = useState<string | null>(null);
  const { plan, models } = schedule;
  const used = new Set(plan.rubrics.map((r) => r.model ?? NONE));
  const now = used.size === 1 ? [...used][0]! : MIXED;
  const value = draft ?? now;
  const label = t(`llm.channel.${channel}`);
  const apply = () => save.mutate({ ...plan, rubrics: plan.rubrics.map((r) => ({ ...r, model: value === NONE ? null : value })) }, {
    onSuccess: () => { setDraft(null); toast.success(t('llm.channel.saved')); },
    onError: () => toast.error(t('editorial.error')),
  });
  return (
    <SettingRow title={label} hint={t(now === MIXED ? 'llm.channel.mixedHint' : 'llm.channel.hint')}>
      <Cluster>
        <Select label={label} hideLabel value={value} disabled={save.isPending} onValueChange={setDraft}
          options={[...(now === MIXED ? [{ value: MIXED, label: t('llm.channel.mixed') }] : []), { value: NONE, label: t('editorial.settings.model.template') }, ...models.map((m) => ({ value: m, label: m }))]} />
        {value !== now && value !== MIXED && <Button size="sm" variant="fill" loading={save.isPending} onClick={apply}>{t('llm.channel.apply')}</Button>}
      </Cluster>
    </SettingRow>
  );
}

/** Кто пишет в каналы: модель дайджеста и рубрик каждого канала. */
export function ChannelModels() {
  const { t } = useTranslation('admin');
  const anime = useSchedule('anime').data;
  const manga = useSchedule('manga').data;
  if (!anime || !manga) return null;
  return (
    <Panel title={t('llm.channel.title')}>
      <DigestChoice models={anime.models} />
      <ChannelModel channel="anime" schedule={anime} />
      <ChannelModel channel="manga" schedule={manga} />
    </Panel>
  );
}
