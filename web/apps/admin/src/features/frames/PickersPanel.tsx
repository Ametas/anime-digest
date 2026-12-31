import { useTranslation } from '@anime-hub/i18n';
import { Panel, Select, SettingRow, toast } from '@anime-hub/ui';
import { useArenaSettings } from '../arena';
import { type FramePickers, useFrameTest, useSetPickers } from './hooks';

/** «Как показала проверка» и «без второй»: у пустой строки в `Select` роль подсказки. */
const AUTO = 'auto';
const NONE = 'none';

/** Кто выбирает кадры для слайдов канала: главная модель решает, вторая подтверждает и подстраховывает. */
export function PickersPanel({ pickers }: { pickers: FramePickers }) {
  const { t } = useTranslation('admin');
  const save = useSetPickers();
  const models = (useArenaSettings().data?.models ?? []).map((m) => ({ value: m.model, label: m.model }));
  const { main = null, second = null, chosen } = pickers;
  if (models.length === 0) return null;
  const put = (body: { main: string | null; second: string | null }) => save.mutate(body, { onError: () => toast.error(t('frames.pickers.failed')) });
  return (
    <Panel title={t('frames.pickers.title')} aside={chosen ? undefined : t('frames.pickers.auto')}>
      <SettingRow title={t('frames.pickers.main')} hint={t('frames.pickers.mainHint')}>
        <Select
          label={t('frames.pickers.main')}
          hideLabel
          options={[{ value: AUTO, label: !chosen && main ? t('frames.pickers.best', { model: main }) : t('frames.pickers.byTest') }, ...models]}
          value={chosen && main ? main : AUTO}
          disabled={save.isPending}
          onValueChange={(v) => put(v === AUTO ? { main: null, second: null } : { main: v, second: second === v ? null : second })}
        />
      </SettingRow>
      <SettingRow title={t('frames.pickers.second')} hint={t('frames.pickers.secondHint')}>
        <Select
          label={t('frames.pickers.second')}
          hideLabel
          options={[{ value: NONE, label: t('frames.pickers.none') }, ...models.filter((m) => m.value !== main)]}
          value={second ?? NONE}
          disabled={save.isPending || !main}
          onValueChange={(v) => put({ main, second: v === NONE ? null : v })}
        />
      </SettingRow>
    </Panel>
  );
}

/** То же для экрана моделей: выбор грузится сам, без набора кадров на экране. */
export function FramePickersPanel() {
  const q = useFrameTest();
  return q.data ? <PickersPanel pickers={q.data.pickers} /> : null;
}
