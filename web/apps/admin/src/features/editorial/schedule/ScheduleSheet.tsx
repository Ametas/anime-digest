import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, DayTabs, Field, Select, Sheet, SkeletonRows, toast } from '@anime-hub/ui';
import { useState } from 'react';
import type { Channel, Rubric } from '../useEditorial';
import { DayPlan } from './DayPlan';
import { type ChannelSchedule, dayLoad, isoDay, loadTone, type SchedulePlan, standard, WEEK } from './plan';
import styles from './Schedule.module.css';
import { useSaveSchedule, useSchedule } from './useSchedule';
import { WeekLoad } from './WeekLoad';

/** Расписание канала: неделя по дням, загрузка и пауза. Правится черновик, в канал он попадает одной кнопкой. */
export function ScheduleSheet({ channel, open, onOpenChange, onOpenRubric }: { channel: Channel; open: boolean; onOpenChange: (open: boolean) => void; /** Перейти к остальным настройкам рубрики. */ onOpenRubric: (rubric: Rubric) => void }) {
  const { t } = useTranslation('admin');
  const q = useSchedule(channel);
  const [draft, setDraft] = useState<SchedulePlan | null>(null);
  const [leaving, setLeaving] = useState<(() => void) | null>(null);
  const dirty = draft !== null && JSON.stringify(draft) !== JSON.stringify(q.data?.plan);
  const discard = () => { setDraft(null); setLeaving(null); };
  // несохранённую неделю не теряем: сначала спрашиваем
  const leave = (go: () => void) => {
    if (dirty) return setLeaving(() => go);
    discard();
    go();
  };
  return (
    <Sheet open={open} onOpenChange={(next) => (next ? onOpenChange(true) : leave(() => onOpenChange(false)))} title={t(`editorial.plan.title.${channel}`)} closeLabel={t('editorial.plan.closeSheet')}>
      {q.isPending && <SkeletonRows rows={6} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && (
        <Week channel={channel} schedule={q.data} plan={draft ?? q.data.plan} dirty={dirty} onChange={(next) => { setLeaving(null); setDraft(next); }}
          onSaved={() => setDraft(null)} onReset={discard} leaving={leaving && (() => { discard(); leaving(); })}
          onOpen={(rubric) => leave(() => { onOpenChange(false); onOpenRubric(rubric); })} />
      )}
    </Sheet>
  );
}

function Week({ channel, schedule, plan, dirty, onChange, onSaved, onReset, leaving, onOpen }: {
  channel: Channel;
  schedule: ChannelSchedule;
  plan: SchedulePlan;
  dirty: boolean;
  onChange: (next: SchedulePlan) => void;
  onSaved: () => void;
  onReset: () => void;
  /** Уйти без сохранения; `null` — никто не уходит. */
  leaving: (() => void) | null;
  onOpen: (rubric: Rubric) => void;
}) {
  const { t } = useTranslation('admin');
  const { weekday } = useFormat();
  const save = useSaveSchedule(channel);
  const today = isoDay(schedule.today);
  const [day, setDay] = useState(today);
  const submit = () => save.mutate(plan, {
    onSuccess: () => { onSaved(); toast.success(t('editorial.plan.saved')); },
    onError: () => toast.error(t('editorial.plan.failed')),
  });
  return (
    <div className={styles.week}>
      <WeekLoad plan={plan} schedule={schedule} />
      <DayTabs aria-label={t('editorial.plan.days')} value={String(day)} onValueChange={(v) => setDay(Number(v))}
        days={WEEK.map(({ iso, date }) => {
          const count = dayLoad(plan, iso);
          return { value: String(iso), weekday: weekday(date), number: String(count), note: t('editorial.plan.posts', { count }), today: iso === today, load: { filled: count, total: schedule.day_load, tone: loadTone(count, schedule.day_load) } };
        })}>
        <DayPlan key={day} day={day} schedule={schedule} plan={plan} onChange={onChange} onOpen={onOpen} />
      </DayTabs>
      <div className={styles.fields}>
        <Select label={t('editorial.plan.reactions.label')} value={plan.reactions} onValueChange={(v) => onChange({ ...plan, reactions: v as SchedulePlan['reactions'] })}
          options={(['apt', 'always', 'never'] as const).map((mode) => ({ value: mode, label: t(`editorial.plan.reactions.${mode}`) }))} />
        <Field label={t('editorial.plan.pause')} type="date" min={schedule.today} value={plan.paused_until ?? ''} onChange={(e) => onChange({ ...plan, paused_until: e.target.value || null })} />
      </div>
      <p className={styles.hint}>{t('editorial.plan.reactions.hint')}</p>
      <p className={styles.hint}>{t('editorial.plan.pauseHint')}</p>
      <footer className={styles.foot}>
        {leaving && <p role="alert" className={styles.warn}>{t('editorial.plan.unsaved')}</p>}
        <Button variant="fill" disabled={!dirty} loading={save.isPending} onClick={submit}>{t('editorial.plan.save')}</Button>
        {leaving ? <Button variant="danger" onClick={leaving}>{t('editorial.plan.leave')}</Button>
          : dirty && <Button onClick={onReset}>{t('editorial.plan.reset')}</Button>}
        <Button onClick={() => onChange(standard(plan, schedule.outlook))}>{t('editorial.plan.standard')}</Button>
      </footer>
    </div>
  );
}
