import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, EmptyState, Field, Panel, Select } from '@anime-hub/ui';
import { type ReactNode, useState } from 'react';
import { Cluster } from '../../../shared/Cluster';
import { type Code, DIGEST, rubricLabel } from '../rubrics';
import { states } from '../states';
import { type Rubric, twin } from '../useEditorial';
import { addTo, type ChannelSchedule, dayLoad, fromClock, isoDay, moveTo, needs, neighbours, patchRubric, removeFrom, replace, type RubricPlan, type SchedulePlan, toClock, WEEK } from './plan';
import styles from './Schedule.module.css';

const NONE = '__none__';
/** Сколько тем держать в запасе; границы те же, что в API. */
const TARGETS = Array.from({ length: 10 }, (_, i) => i + 1);
type Mode = RubricPlan['mode'];
type DigestPlan = NonNullable<SchedulePlan['digest']>;
/** Место в неделе: день и что в нём выбрано; `null` — сам день. */
export type Place = { day: number; code: Code | null };
/** `at` — куда переехал выбор вместе с правкой: рубрику перенесли, заменили или убрали. */
type Edit = { plan: SchedulePlan; onChange: (next: SchedulePlan, at?: Place) => void };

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
  const dayName = (iso: number) => weekday(WEEK[iso - 1]!.date);
  const patch = (next: Partial<RubricPlan>) => onChange(patchRubric(plan, r.rubric, next));
  const outlook = schedule.outlook.find((o) => o.rubric === r.rubric);
  const state = day === isoDay(schedule.today) ? outlook?.today : null;
  const near = neighbours(plan, day, r);
  const others = plan.rubrics.filter((x) => !x.weekdays.includes(day)).map((x) => ({ value: x.rubric, label: rubricLabel(t, x.rubric) }));
  const themed = outlook?.stock != null;
  const lack = needs(r, outlook);
  const warnings = [
    r.mode === 'manual' && t('editorial.plan.off'),
    lack.model && t('editorial.plan.needModel'),
    lack.topics && t(`editorial.plan.topics.${lack.why}`, { count: lack.proposed }),
    near.length > 0 && t('editorial.plan.close', { names: near.map((code) => rubricLabel(t, code)).join(', ') }),
  ].filter((w): w is string => Boolean(w));
  return (
    <Slot title={rubricLabel(t, r.rubric)} badges={<>
      {state && <Badge tone={states[state].tone}>{t('editorial.plan.todayState', { state: t(`editorial.state.${state}`) })}</Badge>}
      {outlook?.stock != null && <Badge tone={outlook.stock > 0 ? 'neutral' : 'warn'}>{t('editorial.plan.stock', { count: outlook.stock })}</Badge>}
      {lack.proposed > 0 && <Badge tone="warn">{t('editorial.plan.topics.proposed', { count: lack.proposed })}</Badge>}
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
        <Pick label={t('editorial.plan.replace')} options={others} onPick={(next) => onChange(replace(plan, r.rubric, next as Rubric, day), { day, code: next as Rubric })} />
        <Pick label={t('editorial.plan.move')} options={WEEK.filter(({ iso }) => !r.weekdays.includes(iso)).map(({ iso }) => ({ value: String(iso), label: dayName(iso) }))}
          onPick={(to) => onChange(moveTo(plan, r.rubric, day, Number(to)), { day: Number(to), code: r.rubric })} />
        <Button size="sm" onClick={() => onChange(removeFrom(plan, r.rubric, day), { day, code: null })}>{t('editorial.plan.remove')}</Button>
        <Button size="sm" onClick={() => onOpen(r.rubric)}>{t('editorial.plan.open')}</Button>
      </div>
    </Slot>
  );
}

/** Сам день: сколько в нём постов и какую рубрику ещё поставить. */
function DaySlot({ day, schedule, plan, onChange }: Edit & { day: number; schedule: ChannelSchedule }) {
  const { t } = useTranslation('admin');
  const { weekdayName } = useFormat();
  const count = dayLoad(plan, day);
  const free = plan.rubrics.filter((r) => !r.weekdays.includes(day));
  return (
    <Panel role="group" aria-label={weekdayName(WEEK[day - 1]!.date)} title={weekdayName(WEEK[day - 1]!.date)} aside={t('editorial.plan.dayLoad', { count, norm: schedule.day_load })} flow>
      {free.length === 0 && <EmptyState title={t('editorial.plan.allPlaced')} />}
      {free.length > 0 && <p>{t('editorial.plan.addHint')}</p>}
      <ul className={styles.free}>
        {free.map((r) => (
          <li key={r.rubric}>
            <Button variant="row" aria-label={t('editorial.plan.addOne', { name: rubricLabel(t, r.rubric) })} onClick={() => onChange(addTo(plan, r.rubric, day), { day, code: r.rubric })}>{rubricLabel(t, r.rubric)}</Button>
            <span>{toClock(r.publish_minute)}</span>
          </li>
        ))}
      </ul>
    </Panel>
  );
}

/** Карточка выбранного места недели: дайджест, рубрика дня или сам день. */
export function PlaceCard({ place, onOpen, ...edit }: Edit & { place: Place; schedule: ChannelSchedule; onOpen: (rubric: Rubric) => void }) {
  const { plan, onChange } = edit;
  if (place.code === DIGEST && plan.digest) return <DigestSlot digest={plan.digest} plan={plan} onChange={onChange} />;
  const rubric = plan.rubrics.find((r) => r.rubric === place.code && r.weekdays.includes(place.day));
  return rubric ? <RubricSlot rubric={rubric} day={place.day} onOpen={onOpen} {...edit} /> : <DaySlot day={place.day} {...edit} />;
}
