import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Medallion, SettingRow, Select, Switch, toast } from '@anime-hub/ui';
import { useState } from 'react';
import { IconEditor } from './IconEditor';
import { KindParams } from './KindParams';
import { type Frame, type PutRule, type Rule, useSaveRule } from './hooks';
import { buildParams, emptyParams, KINDS, MASCOTS, type ParamsDraft, readParams } from './params';
import styles from './Awards.module.css';

const RARITIES = ['common', 'uncommon', 'rare', 'epic', 'legendary', 'mythic'] as const;
const ICONS = ['bolt', 'calendar', 'credits', 'degree', 'heart', 'manga', 'paw', 'planet', 'play', 'star', 'custom'] as const;

interface Draft {
  code: string;
  kind: string;
  goal: string;
  rarity: string;
  icon: string;
  iconId: string | null;
  iconPreview: string | null;
  title: string;
  condition: string;
  hint: string;
  replies: Record<(typeof MASCOTS)[number], string>;
  enabled: boolean;
  secret: boolean;
  params: ParamsDraft;
  reason: string;
}

function start(rule: Rule | null): Draft {
  return {
    code: rule?.code ?? '',
    kind: rule?.kind ?? 'titles',
    goal: String(rule?.goal ?? 1),
    rarity: rule?.rarity ?? 'rare',
    icon: rule?.icon ?? 'star',
    iconId: rule?.icon_id ?? null,
    iconPreview: rule?.artwork_url ? `${rule.artwork_url}&size=256` : null,
    title: rule?.title ?? '',
    condition: rule?.condition ?? '',
    hint: rule?.hint ?? '',
    replies: { aya: rule?.replies.aya ?? '', rei: rule?.replies.rei ?? '', yuki: rule?.replies.yuki ?? '', kai: rule?.replies.kai ?? '' },
    enabled: rule?.enabled ?? true,
    secret: rule?.secret ?? true,
    params: rule ? readParams(rule) : emptyParams,
    reason: '',
  };
}

const text = (s: string) => (s.trim() === '' ? null : s.trim());

/**
 * Конструктор награды: условие по виду правила, значок (встроенный или свой с редактором), название, условие и намёк, реплики маскота.
 * Название, условие и реплики видит только тот, кто получил награду; до этого человек видит закрытую рамку и намёк. У несекретной награды название, условие и прогресс видны сразу.
 */
export function RuleEditor({ rule, frames, onDone }: { rule: Rule | null; frames: Frame[]; onDone: () => void }) {
  const { t } = useTranslation('admin');
  const save = useSaveRule();
  const [d, setD] = useState<Draft>(() => start(rule));
  const set = <K extends keyof Draft>(key: K, value: Draft[K]) => setD((prev) => ({ ...prev, [key]: value }));
  const params = buildParams(d.kind, d.params);
  const whole = d.kind === 'franchise_complete' && d.params.all;
  const goal = whole ? 1 : Number(d.goal);
  const valid = params !== null && Number.isInteger(goal) && goal >= 1 && d.title.trim() !== '' && d.condition.trim() !== ''
    && (rule !== null || /^[a-z][a-z0-9_]{1,40}$/.test(d.code)) && (d.icon !== 'custom' || d.iconId !== null);
  const frame = frames.find((f) => f.rarity === d.rarity) ?? frames[0];

  const submit = () => {
    if (!valid || params === null) return;
    const body: PutRule = {
      kind: d.kind, params: params as never, goal, rarity: d.rarity, icon: d.icon, icon_id: d.icon === 'custom' ? d.iconId : null,
      title: d.title.trim(), condition: d.condition.trim(), hint: text(d.hint),
      replies: { aya: text(d.replies.aya), rei: text(d.replies.rei), yuki: text(d.replies.yuki), kai: text(d.replies.kai) },
      enabled: d.enabled, secret: d.secret, ...(d.reason.trim() !== '' && { reason: d.reason.trim() }),
    };
    save.mutate({ code: rule?.code ?? d.code, body }, { onSuccess: () => { toast.success(t('awards.saved')); onDone(); }, onError: () => toast.error(t('awards.failed')) });
  };

  return (
    <div className={styles.form}>
      <div className={styles.preview}>
        {frame && <span className={styles.medal}><Medallion artwork={frame.artwork} tone={d.rarity as never} label={t(`common:awards.rarity.${d.rarity}`)} mystery compact /></span>}
        <p className={styles.muted}>{t('awards.previewHint')}</p>
      </div>

      <section className={styles.section} aria-label={t('awards.sections.what')}>
        <h3>{t('awards.sections.what')}</h3>
        {rule === null && <Field label={t('awards.code')} value={d.code} onChange={(e) => set('code', e.target.value)} placeholder="loyal_dog" />}
        <Select label={t('awards.kind.label')} value={d.kind} options={KINDS.map((k) => ({ value: k, label: t(`awards.kind.${k}`) }))} onValueChange={(kind) => set('kind', kind)} />
        <KindParams kind={d.kind} value={d.params} onChange={(next) => set('params', next)} />
        {!whole && <Field label={t('awards.goal')} inputMode="numeric" value={d.goal} onChange={(e) => set('goal', e.target.value)} />}
      </section>

      <section className={styles.section} aria-label={t('awards.sections.look')}>
        <h3>{t('awards.sections.look')}</h3>
        <div className={styles.two}>
          <Select label={t('awards.rarity')} value={d.rarity} options={RARITIES.map((r) => ({ value: r, label: t(`common:awards.rarity.${r}`) }))} onValueChange={(rarity) => set('rarity', rarity)} />
          <Select label={t('awards.icon.label')} value={d.icon} options={ICONS.map((i) => ({ value: i, label: t(`awards.icon.names.${i}`) }))} onValueChange={(icon) => set('icon', icon)} />
        </div>
        {d.icon === 'custom' && (
          <>
            {d.iconPreview && <p className={styles.muted}>{t('awards.icon.current')}: <img src={d.iconPreview} alt="" width={64} height={64} /></p>}
            <IconEditor rarity={d.rarity} frames={frames} onUploaded={(id, preview) => setD((prev) => ({ ...prev, iconId: id, iconPreview: preview }))} />
          </>
        )}
      </section>

      <section className={styles.section} aria-label={t('awards.sections.texts')}>
        <h3>{t('awards.sections.texts')}</h3>
        <Field label={t('awards.title_field')} value={d.title} maxLength={60} onChange={(e) => set('title', e.target.value)} />
        <Field label={t('awards.condition')} multiline rows={2} maxLength={200} value={d.condition} onChange={(e) => set('condition', e.target.value)} />
        <Field label={t('awards.hint')} value={d.hint} maxLength={120} onChange={(e) => set('hint', e.target.value)} />
        <p className={styles.muted}>{t(d.secret ? 'awards.textsHint' : 'awards.openTextsHint')}</p>
      </section>

      <section className={styles.section} aria-label={t('awards.sections.replies')}>
        <h3>{t('awards.sections.replies')}</h3>
        {MASCOTS.map((v) => (
          <Field key={v} label={t(`mascots.${v}.name`, { ns: 'common' })} multiline rows={2} maxLength={300} value={d.replies[v]} onChange={(e) => set('replies', { ...d.replies, [v]: e.target.value })} />
        ))}
        <p className={styles.muted}>{t('awards.repliesHint')}</p>
      </section>

      <section className={styles.section}>
        <SettingRow title={t('awards.secret')} hint={t('awards.secretHint')}>
          <Switch aria-label={t('awards.secret')} checked={d.secret} onCheckedChange={(v) => set('secret', v)} />
        </SettingRow>
        <SettingRow title={t('awards.enabled')} hint={t('awards.enabledHint')}>
          <Switch aria-label={t('awards.enabled')} checked={d.enabled} onCheckedChange={(v) => set('enabled', v)} />
        </SettingRow>
        <Field label={t('awards.reason')} value={d.reason} maxLength={150} onChange={(e) => set('reason', e.target.value)} />
        <p className={styles.muted}>{t('awards.reasonHint')}</p>
        <div className={styles.actions}>
          <Button variant="fill" disabled={!valid} loading={save.isPending} onClick={submit}>{t('awards.save')}</Button>
          <Button onClick={onDone}>{t('awards.cancel')}</Button>
        </div>
      </section>
    </div>
  );
}
