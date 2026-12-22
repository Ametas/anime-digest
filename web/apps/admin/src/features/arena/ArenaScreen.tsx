import { ConnectionsPanel } from './ConnectionsPanel';
import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Button, Chip, DataTable, EmptyState, Field, Panel, Select, SkeletonRows } from '@anime-hub/ui';
import { useState } from 'react';
import { BattlePanel } from './BattlePanel';
import { SettingsPanel } from './SettingsPanel';
import { useArenaFormat } from './format';
import { type ArenaError, type Persona, useArenaSettings, useArenaStats, useArenaStatus, useBattles, useStartBattle } from './hooks';
import styles from './Arena.module.css';

/** Новый диалог: характер маскота, из каких моделей выбирать (не выбрано — из всех; одна — одиночный режим с ней), запрос. */
function StartPanel({ onStarted, turnsLeft, solo, personas }: { onStarted: (id: number) => void; turnsLeft: number; solo: boolean; personas: Persona[] }) {
  const { t } = useTranslation('admin');
  const [text, setText] = useState('');
  const [persona, setPersona] = useState<Persona>(personas[0] ?? 'aya');
  const [chosen, setChosen] = useState<string[]>([]);
  const models = useArenaSettings().data?.models ?? [];
  const start = useStartBattle();
  const error = start.error as ArenaError | null;
  // одиночный диалог: выбрана одна модель или подключена всего одна
  const single = chosen.length === 1 || (chosen.length === 0 && solo);
  const toggle = (id: string) => setChosen((c) => (c.includes(id) ? c.filter((x) => x !== id) : [...c, id]));
  return (
    <Panel title={single ? t('arena.solo.new') : t('arena.new')} aside={t('arena.turnsLeft', { count: turnsLeft })} flow>
      {single && <p className={styles.hint}>{t('arena.solo.hint')}</p>}
      <form
        className={styles.composer}
        onSubmit={(e) => {
          e.preventDefault();
          start.mutate({ text, persona, models: chosen }, { onSuccess: (b) => { setText(''); onStarted(b.id); } });
        }}
      >
        <div className={styles.inputs}>
          <Select label={t('arena.persona.label')} options={personas.map((p) => ({ value: p, label: t(`mascots.${p}.name`, { ns: 'common' }) }))} value={persona} onValueChange={(v) => setPersona(v as Persona)} />
          {models.length > 1 && (
            <div className={styles.models}>
              <p className={styles.label}>{t('arena.models.label')}</p>
              <div className={styles.chips}>
                {models.map((m) => <Chip key={m.model} pressed={chosen.includes(m.model)} onPressedChange={() => toggle(m.model)}>{m.model}</Chip>)}
              </div>
              <p className={styles.hint}>{t('arena.models.hint')}</p>
            </div>
          )}
          <Field multiline label={t('arena.prompt')} placeholder={t('arena.placeholder')} value={text} onChange={(e) => setText(e.target.value)} maxLength={4000} rows={4} error={error ? t('arena.error', { detail: error.message }) : undefined} />
        </div>
        <Button type="submit" loading={start.isPending} disabled={text.trim() === '' || turnsLeft === 0}>{single ? t('arena.solo.ask') : t('arena.ask')}</Button>
        {start.isPending && <p className={styles.hint} role="status">{single ? t('arena.solo.thinking') : t('arena.thinking')}</p>}
      </form>
    </Panel>
  );
}

function History({ selected, onOpen }: { selected: number | null; onOpen: (id: number) => void }) {
  const { t } = useTranslation('admin');
  const { dateTime } = useFormat();
  const q = useBattles();
  const items = q.data?.items ?? [];
  return (
    <Panel title={t('arena.history')} flow>
      {q.isPending && <SkeletonRows rows={3} aria-label={t('common.loading')} />}
      {q.data && items.length === 0 && <EmptyState title={t('arena.noBattles')} />}
      {items.length > 0 && (
        <DataTable
          aria-label={t('arena.history')}
          minWidth={420}
          columns={[
            { key: 'prompt', label: t('arena.prompt') },
            { key: 'when', label: t('arena.when') },
            { key: 'state', label: t('arena.state') },
          ]}
          rows={items.map((i) => ({
            key: String(i.id),
            open: true,
            dim: i.id !== selected && selected !== null,
            cells: [
              <Button key="b" variant="row" onClick={() => onOpen(i.id)}>{i.first_prompt}</Button>,
              dateTime(i.created_at),
              i.vote ? t(i.model_b == null ? `arena.solo.verdict.${i.vote}` : `arena.verdict.${i.vote}`) : i.model_b == null && i.model_a != null ? t('arena.solo.aside') : t('arena.blind'),
            ],
          }))}
        />
      )}
    </Panel>
  );
}

function StatsPanel() {
  const { t } = useTranslation('admin');
  const { number } = useFormat();
  const { money, seconds, percent } = useArenaFormat();
  const q = useArenaStats();
  const models = q.data?.models ?? [];
  return (
    <Panel title={t('arena.stats.title')} aside={t('arena.stats.aside')} flow>
      {q.isPending && <SkeletonRows rows={2} aria-label={t('common.loading')} />}
      {q.data && models.length === 0 && <EmptyState title={t('arena.stats.empty')} />}
      {models.length > 0 && (
        <DataTable
          aria-label={t('arena.stats.title')}
          minWidth={900}
          columns={[
            { key: 'model', label: t('arena.stats.model') },
            { key: 'prompt', label: t('arena.stats.prompt') },
            { key: 'effort', label: t('arena.stats.effort') },
            { key: 'battles', label: t('arena.stats.battles'), numeric: true },
            { key: 'wins', label: t('arena.stats.wins'), numeric: true },
            { key: 'losses', label: t('arena.stats.losses'), numeric: true },
            { key: 'ties', label: t('arena.stats.ties'), numeric: true },
            { key: 'bad', label: t('arena.stats.bad'), numeric: true },
            { key: 'good', label: t('arena.stats.good'), numeric: true },
            { key: 'cost', label: t('arena.stats.cost'), numeric: true },
            { key: 'latency', label: t('arena.stats.latency'), numeric: true },
            { key: 'cache', label: t('arena.stats.cache'), numeric: true },
            { key: 'errors', label: t('arena.stats.errors'), numeric: true },
          ]}
          rows={models.map((m) => ({
            key: `${m.prompt_version}/${m.model}/${m.effort ?? ''}`,
            cells: [
              m.model,
              m.prompt_version,
              m.effort ? t(`arena.settings.effort.${m.effort}`) : t('arena.settings.default'),
              number(m.battles),
              number(m.wins),
              number(m.losses),
              number(m.ties),
              number(m.bad),
              number(m.good),
              money(m.avg_cost),
              seconds(m.avg_latency_ms),
              percent(m.cache_share),
              number(m.errors),
            ],
          }))}
        />
      )}
    </Panel>
  );
}

/** Арена моделей: слепое сравнение ответов двух моделей на запросах владельца (его дневник — в контексте), оценка, сводка по моделям. Только для админской сессии. */
export function ArenaScreen() {
  const { t } = useTranslation('admin');
  const status = useArenaStatus();
  const [selected, setSelected] = useState<number | null>(null);
  if (status.isPending) return <Panel title={t('arena.title')}><SkeletonRows rows={3} aria-label={t('common.loading')} /></Panel>;
  if (status.isError || !status.data) return <Panel title={t('arena.title')}><p role="alert">{t('arena.needSession')}</p></Panel>;
  if (!status.data.ready) return <><ConnectionsPanel /><Panel title={t('arena.title')}><EmptyState title={t('arena.notReady.title')}>{t('arena.notReady.hint')}</EmptyState></Panel></>;
  return (
    <>
      <ConnectionsPanel />
      <SettingsPanel />
      <StartPanel onStarted={setSelected} turnsLeft={status.data.turns_left_today} solo={status.data.solo} personas={status.data.personas} />
      {selected !== null && <BattlePanel key={selected} id={selected} />}
      <StatsPanel />
      <History selected={selected} onOpen={setSelected} />
    </>
  );
}
