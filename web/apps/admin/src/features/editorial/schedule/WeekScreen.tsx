import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Button, Field, morph, Panel, Reveal, Select, SkeletonRows, toast, useMedia } from '@anime-hub/ui';
import { useState } from 'react';
import { useBlocker, useNavigate } from 'react-router';
import { SaveBar } from '../../../shared/SaveBar';
import { Screen } from '../../../shared/Screen';
import { Aside, Split } from '../../../shared/Split';
import { ChannelSwitch, useChannel } from '../ChannelSwitch';
import { rubricPath } from '../rubrics';
import { type Channel, useWholeHistory } from '../useEditorial';
import { type Place, PlaceCard } from './PlaceCard';
import { type ChannelSchedule, isoDay, paused, type SchedulePlan, standard } from './plan';
import styles from './Schedule.module.css';
import { useSaveSchedule, useSchedule } from './useSchedule';
import { WeekBoard } from './WeekBoard';
import { WeekLoad } from './WeekLoad';

/** «Неделя»: расписание канала на одном экране. Правится черновик, в канал он попадает одной кнопкой. */
export function WeekScreen() {
  const { t } = useTranslation('admin');
  const channel = useChannel();
  const q = useSchedule(channel);
  return (
    <Screen actions={<ChannelSwitch />}>
      {q.isPending && <SkeletonRows rows={6} aria-label={t('common.loading')} />}
      {q.isError && <p role="alert">{t('editorial.error')}</p>}
      {q.data && <Week key={channel} channel={channel} schedule={q.data} />}
    </Screen>
  );
}

function Week({ channel, schedule }: { channel: Channel; schedule: ChannelSchedule }) {
  const { t } = useTranslation('admin');
  const { dayMonth } = useFormat();
  const navigate = useNavigate();
  const save = useSaveSchedule(channel);
  const posts = useWholeHistory(true).data ?? [];
  const wide = useMedia('(min-width: 100rem)');
  const narrow = useMedia('(max-width: 60rem)');
  const [draft, setDraft] = useState<SchedulePlan | null>(null);
  const [picked, setPicked] = useState<Place | null>(null);
  const plan = draft ?? schedule.plan;
  const dirty = draft !== null && JSON.stringify(draft) !== JSON.stringify(schedule.plan);
  // несохранённую неделю не теряем: сначала спрашиваем
  const leaving = useBlocker(dirty);
  const place = picked ?? (wide ? { day: isoDay(schedule.today), code: null } : null);
  const change = (next: SchedulePlan, at?: Place) => {
    if (leaving.state === 'blocked') leaving.reset();
    if (at) morph(() => { setDraft(next); setPicked(at); });
    else setDraft(next);
  };
  // второе нажатие на то же место закрывает карточку (рядом с неделей она открыта всегда)
  const pick = (next: Place) => setPicked(!wide && place?.day === next.day && place.code === next.code ? null : next);
  const submit = () => save.mutate(plan, {
    onSuccess: () => { setDraft(null); toast.success(t('editorial.plan.saved')); },
    onError: () => toast.error(t('editorial.plan.failed')),
  });
  const card = place && <PlaceCard key={`${place.day}-${place.code}`} place={place} schedule={schedule} plan={plan} onChange={change} onOpen={(rubric) => void navigate(rubricPath(rubric))} />;
  const board = <WeekBoard schedule={schedule} plan={plan} posts={posts} place={place} onPick={pick} inline={narrow ? card : undefined} />;
  return (
    <>
      {paused(plan, schedule.today) && <p className={styles.warn} role="status">{t('editorial.plan.paused', { day: dayMonth(plan.paused_until!) })}</p>}
      <WeekLoad plan={plan} schedule={schedule} />
      {wide ? <Split kind="side">{board}<Aside id={`${place!.day}-${place!.code}`}>{card}</Aside></Split> : board}
      {!wide && !narrow && <Reveal open={card !== null}>{card}</Reveal>}
      <Panel>
        <Accordion type="single" collapsible>
          <AccordionItem value="rules" title={t('editorial.plan.rules')}>
            <div className={styles.rules}>
              <div className={styles.fields}>
                <Select label={t('editorial.plan.reactions.label')} value={plan.reactions} onValueChange={(v) => change({ ...plan, reactions: v as SchedulePlan['reactions'] })}
                  options={(['apt', 'always', 'never'] as const).map((mode) => ({ value: mode, label: t(`editorial.plan.reactions.${mode}`) }))} />
                <Field label={t('editorial.plan.pause')} type="date" min={schedule.today} value={plan.paused_until ?? ''} onChange={(e) => change({ ...plan, paused_until: e.target.value || null })} />
              </div>
              <p className={styles.hint}>{t('editorial.plan.reactions.hint')}</p>
              <p className={styles.hint}>{t('editorial.plan.pauseHint')}</p>
              <Button size="sm" onClick={() => morph(() => setDraft(standard(plan, schedule.outlook)))}>{t('editorial.plan.standard')}</Button>
            </div>
          </AccordionItem>
        </Accordion>
      </Panel>
      <SaveBar open={dirty} warning={leaving.state === 'blocked' && t('editorial.plan.unsaved')}>
        <Button variant="fill" loading={save.isPending} onClick={submit}>{t('editorial.plan.save')}</Button>
        {leaving.state === 'blocked' ? <Button variant="danger" onClick={() => { setDraft(null); leaving.proceed(); }}>{t('editorial.plan.leave')}</Button>
          : <Button onClick={() => morph(() => setDraft(null))}>{t('editorial.plan.reset')}</Button>}
      </SaveBar>
    </>
  );
}
