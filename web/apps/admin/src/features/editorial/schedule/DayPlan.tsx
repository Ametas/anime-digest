import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Field, Select } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import { Cluster } from '../../../shared/Cluster';
import { states } from '../states';
import { type Rubric, twin } from '../useEditorial';
import { addTo, type ChannelSchedule, fromClock, isoDay, moveTo, neighbours, onDay, patchRubric, removeFrom, replace, type RubricPlan, type SchedulePlan, toClock, WEEK } from './plan';
import styles from './Schedule.module.css';

const NONE = '__none__';
/** Сколько тем держать в запасе; границы те же, что в API. */
const TARGETS = Array.from({ length: 10 }, (_, i) => i + 1);
type Mode = RubricPlan['mode'];
type DigestPlan = NonNullable<SchedulePlan['digest']>;
type Edit = { plan: SchedulePlan; onChange: (next: SchedulePlan) => void };

function ModeSelect({ value, onChange }: { value: Mode; onChange: (next: Mode) => void }) {
  const { t } = useTranslation('admin');
  return <Select label={t('editorial.settings.mode.label')} value={value} onValueChange={(v) => onChange(v as Mode)}
    options={(['moderated', 'auto', 'manual'] as const).map((mode) => ({ value: mode, label: t(`editorial.plan.mode.${mode}`) }))} />;
}

/** Время выхода. Недописанное или вне границ значение остаётся в поле с ошибкой, черновик хранит прежнее; границы проверяет и API. */
function TimeField({ value, min, max, onChange }: { value: number; min: number; max: number; onChange: (minute: number) => void }) {
  const { t } = useTranslation('admin');
  const [wrong, setWrong] = useState<string | null>(null);
  return <Field label={t('editorial.plan.time')} type="time" required step={300} min={toClock(min)} max={toClock(max)} value={wrong ?? toClock(value)}
    error={wrong !== null ? t('editorial.plan.timeRange', { min: toClock(min), max: toClock(max) }) : undefined}
    onChange={(e) => {
      const next = fromClock(e.target.value);
      const good = next !== null && next >= min && next <= max;
      setWrong(good ? null : e.target.value);
      if (good) onChange(next);
    }} />;
}

/** Действие из списка: выбрал пункт — оно выполнилось, список вернулся к подписи. */
function Pick({ label, options, onPick }: { label: string; options: { value: string; label: string }[]; onPick: (value: string) => void }) {
  if (options.length === 0) return null;
  return <Select label={label} hideLabel value={NONE} onValueChange={(v) => v !== NONE && onPick(v)} options={[{ value: NONE, label }, ...options]} />;
}

function Slot({ title, badges, children }: { title: string; badges?: ReactNode; children: ReactNode }) {
  return (
    <article className={styles.slot} aria-label={title}>
      <header className={styles.slotHead}><h4>{title}</h4><Cluster>{badges}</Cluster></header>
      {children}
    </article>
  );
}

function DigestSlot({ digest, plan, onChange }: Edit & { digest: DigestPlan }) {
  const { t } = useTranslation('admin');
  const patch = (next: Partial<DigestPlan>) => onChange({ ...plan, digest: { ...digest, ...next } });
  return (
    <Slot title={t('editorial.posts.digest')} badges={<Badge tone="lav">{t('editorial.plan.everyDay')}</Badge>}>
      <div className={styles.fields}>
        <TimeField value={digest.publish_minute} min={360} max={720} onChange={(publish_minute) => patch({ publish_minute })} />
        <ModeSelect value={digest.mode} onChange={(mode) => patch({ mode })} />
      </div>
    </Slot>
  );
}

function RubricSlot({ rubric: r, day, schedule, plan, onChange, onOpen }: Edit & { rubric: RubricPlan; day: number; schedule: ChannelSchedule; onOpen: (rubric: Rubric) => void }) {
  const { t } = useTranslation('admin');
  const { weekday } = useFormat();
  const name = (code: string) => t(code === 'digest' ? 'editorial.posts.digest' : `editorial.rubrics.${code}`);
  const dayName = (iso: number) => weekday(WEEK[iso - 1]!.date);
  const patch = (next: Partial<RubricPlan>) => onChange(patchRubric(plan, r.rubric, next));
  const outlook = schedule.outlook.find((o) => o.rubric === r.rubric);
  const state = day === isoDay(schedule.today) ? outlook?.today : null;
  const near = neighbours(plan, day, r);
  const others = plan.rubrics.filter((x) => !x.weekdays.includes(day)).map((x) => ({ value: x.rubric, label: name(x.rubric) }));
  const themed = outlook?.stock != null;
  const proposed = outlook?.proposed ?? 0;
  // без тем выпуску не из чего собраться: говорим, чего именно он ждёт
  const hungry = outlook?.stock === 0 && r.mode !== 'manual' && Boolean(r.model);
  const topicState = outlook?.search === 'queued' || outlook?.search === 'running' ? 'searching'
    : proposed > 0 && !r.topics_auto ? 'decide' : ['model', 'source', 'stopped'].includes(outlook?.search ?? '') ? 'broken' : 'soon';
  const warnings = [
    r.mode === 'manual' && t('editorial.plan.off'),
    outlook?.needs_model && !r.model && t('editorial.plan.needModel'),
    hungry && t(`editorial.plan.topics.${topicState}`, { count: proposed }),
    near.length > 0 && t('editorial.plan.close', { names: near.map(name).join(', ') }),
  ].filter((w): w is string => Boolean(w));
  return (
    <Slot title={name(r.rubric)} badges={<>
      {state && <Badge tone={states[state].tone}>{t('editorial.plan.todayState', { state: t(`editorial.state.${state}`) })}</Badge>}
      {outlook?.stock != null && <Badge tone={outlook.stock > 0 ? 'neutral' : 'warn'}>{t('editorial.plan.stock', { count: outlook.stock })}</Badge>}
      {proposed > 0 && <Badge tone="warn">{t('editorial.plan.topics.proposed', { count: proposed })}</Badge>}
    </>}>
      <div className={styles.fields}>
        <TimeField value={r.publish_minute} min={540} max={1380} onChange={(publish_minute) => patch({ publish_minute })} />
        <ModeSelect value={r.mode} onChange={(mode) => patch({ mode })} />
        <Select label={t('editorial.settings.author.label')} value={r.author ?? NONE} onValueChange={(v) => patch({ author: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.author.mascot') }, ...schedule.authors.map((a) => ({ value: a, label: a }))]} />
        <Select label={t('editorial.settings.model.label')} value={r.model ?? NONE} onValueChange={(v) => patch({ model: v === NONE ? null : v })}
          options={[{ value: NONE, label: t('editorial.settings.model.template') }, ...schedule.models.map((m) => ({ value: m, label: m }))]} />
      </div>
      {themed && (
        <div className={styles.fields}>
          <Select label={t('editorial.plan.topics.target')} value={String(r.topics_target)} onValueChange={(v) => patch({ topics_target: Number(v) })}
            options={TARGETS.map((n) => ({ value: String(n), label: t('editorial.plan.topics.targetOf', { count: n }) }))} />
          {twin(r.rubric) !== 'details' && <Select label={t('editorial.plan.topics.who')} value={r.topics_auto ? 'auto' : 'owner'} onValueChange={(v) => patch({ topics_auto: v === 'auto' })}
            options={(['owner', 'auto'] as const).map((who) => ({ value: who, label: t(`editorial.plan.topics.${who}`) }))} />}
        </div>
      )}
      {warnings.map((w) => <p key={w} className={styles.warn}>{w}</p>)}
      {r.weekdays.length > 1 && <p className={styles.hint}>{t('editorial.plan.shared', { days: r.weekdays.map(dayName).join(', ') })}</p>}
      <div className={styles.actions}>
        <Pick label={t('editorial.plan.replace')} options={others} onPick={(next) => onChange(replace(plan, r.rubric, next as Rubric, day))} />
        <Pick label={t('editorial.plan.move')} options={WEEK.filter(({ iso }) => !r.weekdays.includes(iso)).map(({ iso }) => ({ value: String(iso), label: dayName(iso) }))}
          onPick={(to) => onChange(moveTo(plan, r.rubric, day, Number(to)))} />
        <Button size="sm" onClick={() => onChange(removeFrom(plan, r.rubric, day))}>{t('editorial.plan.remove')}</Button>
        <Button size="sm" onClick={() => onOpen(r.rubric)}>{t('editorial.plan.open')}</Button>
      </div>
    </Slot>
  );
}

/** День недели: дайджест, рубрики по времени и добавление ещё одной. */
export function DayPlan({ day, schedule, plan, onChange, onOpen }: Edit & { day: number; schedule: ChannelSchedule; onOpen: (rubric: Rubric) => void }) {
  const { t } = useTranslation('admin');
  const rubrics = onDay(plan, day);
  const free = plan.rubrics.filter((r) => !r.weekdays.includes(day)).map((r) => ({ value: r.rubric, label: t(`editorial.rubrics.${r.rubric}`) }));
  return (
    <div className={styles.day}>
      {plan.digest && <DigestSlot digest={plan.digest} plan={plan} onChange={onChange} />}
      {rubrics.map((r) => <RubricSlot key={r.rubric} rubric={r} day={day} schedule={schedule} plan={plan} onChange={onChange} onOpen={onOpen} />)}
      {rubrics.length === 0 && <EmptyState title={t('editorial.plan.empty')} />}
      <div className={styles.actions}><Pick label={t('editorial.plan.add')} options={free} onPick={(next) => onChange(addTo(plan, next as Rubric, day))} /></div>
    </div>
  );
}
