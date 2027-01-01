import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, CheckIcon, Segmented, Sheet } from '@anime-hub/ui';
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { loginPage } from '../../session/paths';
import { Composer } from './Composer';
import { EXAMPLES } from './examples';
import { Phrase } from './Phrase';
import { QuestionCard } from './QuestionCard';
import { RowCard } from './RowCard';
import { SavedList } from './SavedList';
import { type SaveSnapshot, unresolved } from './saver';
import type { Session } from './session';
import { blocker, byMention, type CommandLang, countToSave, hasDraft, type TalkSnapshot } from './talk';
import styles from './Commands.module.css';

type Access = components['schemas']['CommandAccess'];

/** Что происходит, одной строкой: её же слышит скринридер. */
function useStatus(talk: TalkSnapshot, saving: SaveSnapshot) {
  const { t } = useTranslation('site');
  if (talk.busy) return t(`commands.busy.${talk.busy}`);
  if (saving.busy) return t('commands.saving');
  if (talk.notice) return t(`commands.notice.${talk.notice}`);
  if (hasDraft(talk)) return t(talk.questions.length || talk.unparsed.length ? 'commands.unsure' : 'commands.review');
  const count = saving.rows.filter((r) => r.state.kind === 'saved').length;
  return saving.rows.length ? t('commands.saved', { count, total: saving.rows.length }) : '';
}

function Hello({ lang, pick }: { lang: CommandLang; pick: (text: string) => void }) {
  const { t } = useTranslation('site');
  return (
    <div className={styles.hello}>
      <p className={styles.question}>{t('commands.hello')}</p>
      <div className={styles.examples}>
        {EXAMPLES[lang].map((text) => <Button key={text} lang={lang} className={styles.example} onClick={() => pick(text)}>{t('commands.quote', { text })}</Button>)}
      </div>
      <p className={styles.meta}>{t('commands.disclosure')}</p>
    </div>
  );
}

/** Остановившаяся очередь: почему стоит и что с ней сделать. */
function Halted({ saving, session }: { saving: SaveSnapshot; session: Session }) {
  const { t } = useTranslation('site');
  const waiting = saving.rows.some((r) => r.state.kind === 'waiting');
  const over = saving.stop === 'login' || saving.stop === 'blocked';
  return (
    <div className={styles.ask}>
      <p className={styles.meta}>{t(saving.stop === 'login' ? 'commands.halted.login' : 'commands.halted.rest')}</p>
      <div className={styles.actions}>
        {saving.stop === 'login' && <Button size="sm" variant="fill" onClick={() => window.location.assign(loginPage())}>{t('commands.login')}</Button>}
        {waiting && !over && <Button size="sm" variant="fill" onClick={session.saver.resume}>{t('commands.resume')}</Button>}
        <Button size="sm" variant="ghost" onClick={session.saver.drop}>{t('commands.dropRest')}</Button>
      </div>
    </div>
  );
}

/** Низ окна: «Записать N тайтлов» и почему пока нельзя. */
function SaveBar({ state, session }: { state: TalkSnapshot; session: Session }) {
  const { t } = useTranslation('site');
  const why = blocker(state);
  const count = countToSave(state);
  return (
    <div className={styles.actions}>
      <Button variant="fill" disabled={why != null} onClick={() => session.saver.save(session.talk.take())}><CheckIcon />{t('commands.save', { count })}</Button>
      <Button variant="ghost" disabled={state.busy != null} onClick={session.talk.clear}>{t('commands.cancel')}</Button>
      {why === 'outdated'
        ? <Button size="sm" onClick={() => void session.talk.refresh()}>{t('commands.recheck')}</Button>
        : why && why !== 'busy' && <span className={styles.meta}>{t(`commands.blocked.${why}`)}</span>}
    </div>
  );
}

/** Окно команд дневника: фраза, вопросы, карточки «было → станет» и запись по кнопке. */
export function CommandWindow({ session, access, open, close }: { session: Session; access: Access; open: boolean; close: () => void }) {
  const { t } = useTranslation('site');
  const { talk, saver } = session;
  const state = useSyncExternalStore(talk.subscribe, talk.snapshot);
  const saving = useSyncExternalStore(saver.subscribe, saver.snapshot);
  const [text, setText] = useState('');
  const body = useRef<HTMLDivElement>(null);
  const composer = useRef<HTMLFormElement>(null);
  const draft = hasDraft(state);
  const pending = saving.rows.some(unresolved);
  const status = useStatus(state, saving);
  const write = (next: string) => { setText(next); composer.current?.querySelector('textarea')?.focus(); };
  const cards = [...state.rows.map((row) => ({ id: row.id, row })), ...state.questions.map((question) => ({ id: question.id, question }))].sort(byMention);

  // ответ с вопросом переводит фокус на вопрос, итог с ошибкой — на проблемную строку
  useEffect(() => { body.current?.querySelector<HTMLElement>('[data-question] :is(input, button:not([aria-label]))')?.focus(); }, [state.answers]);
  useEffect(() => { if (!saving.busy) body.current?.querySelector<HTMLElement>('[data-row-state] button:not(:disabled)')?.focus(); }, [saving.busy]);

  async function send() {
    if (!await talk.say(text.trim())) return;
    setText('');
    saver.forget();
  }
  const rewrite = () => { talk.rewrite(true); write(state.said); };
  const trouble = state.trouble;
  return (
    <Sheet open={open} onOpenChange={(next) => { if (!next) close(); }} variant="center" title={t('commands.title')} closeLabel={t('close', { ns: 'common' })}
      actions={access.languages.length > 1 && <Segmented size="sm" aria-label={t('commands.language')} value={state.lang} onValueChange={talk.setLang} options={access.languages.map((value) => ({ value, label: value.toUpperCase() }))} />}
      footer={(
        <div className={styles.footer}>
          {draft && <SaveBar state={state} session={session} />}
          {state.rewriting && <div className={styles.actions}><span className={styles.meta}>{t('commands.rewriting')}</span><Button size="sm" variant="ghost" onClick={() => { talk.rewrite(false); setText(''); }}>{t('commands.edit.cancel')}</Button></div>}
          <Composer ref={composer} label={t(draft ? 'commands.input.fix' : saving.rows.length ? 'commands.input.more' : 'commands.input.start')} value={text} max={access.max_chars} busy={state.busy === 'text'} disabled={pending || state.busy === 'edit'} change={setText} send={() => void send()} />
          <p className={styles.hint}>{t(saving.busy ? 'commands.leaving' : pending ? 'commands.pending' : 'commands.forget')}</p>
        </div>
      )}>
      <div ref={body} className={styles.window}>
        {state.said && <Phrase state={state} talk={talk} rewrite={rewrite} />}
        <p role="status" className={styles.status}>{status}</p>
        {trouble && <p role="alert" className={styles.warn}>{trouble.seconds ? t('commands.trouble.wait', { seconds: trouble.seconds }) : t(`commands.trouble.${trouble.why}`)}</p>}
        {saving.rows.length > 0 && <SavedList saving={saving} saver={saver} talk={talk} />}
        {saving.stop && pending && <Halted saving={saving} session={session} />}
        {cards.map((card) => ('row' in card
          ? <RowCard key={card.id} row={card.row} talk={talk} editing={state.editing === card.id} busy={state.busy != null} locked={state.rewriting} />
          : <QuestionCard key={card.id} question={card.question} rows={state.rows} talk={talk} busy={state.busy != null} locked={state.rewriting} />))}
        {!draft && !saving.rows.length && <Hello lang={state.lang} pick={write} />}
      </div>
    </Sheet>
  );
}
