import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Select, SkeletonRows, Tabs, TabsContent, TabsList, TabsTrigger } from '@anime-hub/ui';
import { useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { PickList } from '../../shared/PickList';
import { Screen } from '../../shared/Screen';
import { Aside, Split, useWide } from '../../shared/Split';
import { ChannelSwitch, useChannel } from './ChannelSwitch';
import { DigestPanel } from './DigestPanel';
import styles from './Editorial.module.css';
import { PostsBoard } from './posts/PostsBoard';
import { type Code, DIGEST, rubricOptions, START } from './rubrics';
import { type ChannelSchedule, needs, toClock, WEEK } from './schedule/plan';
import { useSchedule } from './schedule/useSchedule';
import { GeneratePanel, SettingsPanel } from './SettingsPanel';
import { TopicsPanel } from './TopicsPanel';
import { type Channel, type Rubric, twin, useEditorial } from './useEditorial';

/** Рубрики с запасом тем. */
const THEMED = ['thoughts', 'details', 'microscope'];
const TABS = ['topics', 'how', 'posts'] as const;
type Tab = (typeof TABS)[number];

/** Подпись рубрики в списке: когда выходит, а если ей чего-то не хватает — чего. */
function useHint(schedule?: ChannelSchedule) {
  const { t } = useTranslation('admin');
  const { weekday } = useFormat();
  return (code: Code): { hint?: string; warn?: boolean; dim?: boolean } => {
    if (!schedule) return {};
    const { plan, outlook } = schedule;
    if (code === DIGEST) return plan.digest ? { hint: plan.digest.mode === 'manual' ? t('editorial.plan.offShort') : `${t('editorial.plan.everyDay')}, ${toClock(plan.digest.publish_minute)}`, dim: plan.digest.mode === 'manual' } : {};
    if (twin(code) === 'note') return { hint: t('editorial.plan.byHand') };
    const r = plan.rubrics.find((x) => x.rubric === code);
    if (!r) return {};
    const lack = needs(r, outlook.find((o) => o.rubric === code));
    if (lack.proposed > 0) return { hint: t('editorial.plan.topics.decideShort', { count: lack.proposed }), warn: true };
    if (!lack.scheduled) return { hint: t('editorial.plan.offShort'), dim: true };
    if (lack.model) return { hint: t('editorial.plan.noModelShort'), warn: true };
    if (lack.topics) return { hint: t('editorial.plan.topics.noneShort'), warn: true };
    return { hint: `${r.weekdays.length === 7 ? t('editorial.plan.everyDay') : r.weekdays.map((iso) => weekday(WEEK[iso - 1]!.date)).join(', ')}, ${toClock(r.publish_minute)}` };
  };
}

/** «Рубрики»: список с подписями, чего рубрика ждёт, и сама рубрика — темы, настройки со сборкой и её выпуски. Выбор хранится в адресе. */
export function RubricsScreen() {
  const { t } = useTranslation('admin');
  const channel = useChannel();
  const wide = useWide();
  const [params, setParams] = useSearchParams();
  const hint = useHint(useSchedule(channel).data);
  const options = rubricOptions(t).filter((r) => r.channel === channel);
  const code = options.find((o) => o.value === params.get('r'))?.value ?? START[channel];
  const pick = (r: string) => setParams({ ...(channel === 'manga' ? { ch: channel } : {}), r }, { replace: true });
  const page = code === DIGEST ? <DigestPage channel={channel} /> : <RubricPage key={code} channel={channel} rubric={code} />;
  return (
    <Screen actions={<ChannelSwitch />}>
      {wide ? (
        <Split kind="list">
          <PickList label={t('editorial.rubric')} value={code} onPick={pick} items={options.map((o) => ({ key: o.value, title: o.label, ...hint(o.value) }))} />
          <Aside id={code}>{page}</Aside>
        </Split>
      ) : (
        <>
          <Select label={t('editorial.rubric')} value={code} options={options} onValueChange={pick} />
          {hint(code).warn && <p className={styles.warn} role="status">{hint(code).hint}</p>}
          {page}
        </>
      )}
    </Screen>
  );
}

function DigestPage({ channel }: { channel: Channel }) {
  const navigate = useNavigate();
  return <><DigestPanel onSchedule={() => void navigate('/channel')} /><PostsBoard channel={channel} only={DIGEST} /></>;
}

function RubricPage({ channel, rubric }: { channel: Channel; rubric: Rubric }) {
  const { t } = useTranslation('admin');
  const navigate = useNavigate();
  const q = useEditorial(rubric);
  const [params, setParams] = useSearchParams();
  const [dirty, setDirty] = useState(false);
  const tabs = TABS.filter((x) => x !== 'topics' || THEMED.includes(twin(rubric)));
  const tab = tabs.find((x) => x === params.get('tab')) ?? tabs[0]!;
  const open = (next: string) => setParams((old) => { old.set('r', rubric); old.set('tab', next); old.delete('post'); return old; }, { replace: true });
  if (q.isPending) return <SkeletonRows rows={5} aria-label={t('common.loading')} />;
  if (!q.data) return <p role="alert">{t('editorial.error')}</p>;
  const toWeek = () => void navigate(channel === 'manga' ? '/channel?ch=manga' : '/channel');
  const pages: Record<Exclude<Tab, 'how'>, () => React.ReactNode> = {
    topics: () => <TopicsPanel data={q.data} onModel={() => open('how')} />,
    posts: () => <PostsBoard channel={channel} only={rubric} />,
  };
  return (
    <Tabs value={tab} onValueChange={open}>
      <TabsList aria-label={t('editorial.tabs.label')}>{tabs.map((x) => <TabsTrigger key={x} value={x}>{t(`editorial.tabs.${x}`)}</TabsTrigger>)}</TabsList>
      {/* настройки не размонтируем: несохранённая подсказка модели не пропадает, пока смотрят темы или выпуски */}
      <TabsContent value="how" forceMount hidden={tab !== 'how'}>
        <div className={styles.stack}>
          <SettingsPanel data={q.data} onDirty={setDirty} onSchedule={toWeek} />
          {twin(rubric) !== 'note' && <GeneratePanel rubric={rubric} model={q.data.settings.model ?? null} unsaved={dirty} />}
        </div>
      </TabsContent>
      {tab !== 'how' && <TabsContent value={tab}><div className={styles.stack}>{pages[tab]()}</div></TabsContent>}
    </Tabs>
  );
}
