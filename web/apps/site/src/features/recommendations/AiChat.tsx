import { useTranslation } from '@anime-hub/i18n';
import { Button, ChoiceCards, EmptyState, reducedMotion, Skeleton, SkeletonGroup } from '@anime-hub/ui';
import { useEffect, useRef, useState } from 'react';
import { MascotSign, useStageMascot } from '../look';
import { AiMessage, Thinking } from './AiMessage';
import { MascotLost } from './askMascot';
import { ChatHello } from './ChatHello';
import { Composer } from './Composer';
import { useAiAsk, useAiStatus } from './hooks';
import { type AiAsk, type ChatMessage, chatHistory, type Persona } from './model';
import { useFollow } from './useFollow';
import styles from './AiChat.module.css';

let nextId = 1;
/** Сколько приветствие уплывает: вместе с `--dur` в стилях. */
const LEAVE_MS = 300;

/** Причина недоступности: нужен тариф или не подключена модель. */
function Unavailable({ reason }: { reason: string | null | undefined }) {
  const { t } = useTranslation('site');
  const key = reason === 'plan' ? 'plan' : 'model';
  return <EmptyState title={t(`recommendations.ai.off.${key}.title`)}>{t(`recommendations.ai.off.${key}.hint`)}</EmptyState>;
}

/**
 * Чат с маскотом: до первого вопроса — знакомство (кто отвечает, с чего начать), потом лента на всю высоту экрана. Выбранный маскот встаёт на фон страницы.
 * Разговор живёт только в этом экране; в вопрос уходят последние сообщения в пределах, которые сообщил API. `active` — чат сейчас на экране: он остаётся
 * смонтированным и при подборе алгоритмом.
 */
export function AiChat({ active }: { active: boolean }) {
  const { t } = useTranslation('site');
  const status = useAiStatus();
  const ask = useAiAsk();
  const [persona, setPersona] = useState<Persona | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [leaving, setLeaving] = useState(false);
  const feed = useRef<HTMLOListElement>(null);
  const composer = useRef<HTMLFormElement>(null);
  const s = status.data;
  const current = persona ?? s?.personas[0] ?? 'aya';
  const started = messages.length > 0;
  useStageMascot(active && s?.available ? current : null);

  useFollow(feed, composer, messages.length);
  useEffect(() => {
    if (!leaving) return;
    const timer = window.setTimeout(() => setLeaving(false), LEAVE_MS);
    return () => window.clearTimeout(timer);
  }, [leaving]);

  if (status.isError) return <EmptyState title={t('recommendations.off.title')}>{t('recommendations.off.hint')}</EmptyState>;
  if (!s) {
    // чат на своём месте: портрет с приветствием, маскоты, поле ввода
    return (
      <SkeletonGroup data-fill-height className={styles.chat} aria-label={t('recommendations.loading')}>
        <div className={styles.wait}>
          <Skeleton width="88px" height="88px" />
          <Skeleton width="min(28rem, 90%)" height="3.5rem" />
          <Skeleton width="100%" height="6rem" />
        </div>
        <Skeleton width="100%" height="58px" />
      </SkeletonGroup>
    );
  }
  if (!s.available) return <Unavailable reason={s.reason} />;
  const out = s.remaining === 0;

  const run = (body: AiAsk) => ask.mutate(body, {
    onSuccess: (reply) => setMessages((m) => [...m, { id: nextId++, role: 'assistant', text: reply.text, picks: reply.picks, persona: body.persona ?? current, seal: reply.seal, refused: reply.refused }]),
  });
  const send = (question: string) => {
    if (ask.isPending || out) return;
    const history = chatHistory(messages, s.max_history);
    if (!started) setLeaving(!reducedMotion());
    setMessages((m) => [...m, { id: nextId++, role: 'user', text: question }]);
    run({ id: crypto.randomUUID(), text: question, persona: current, history });
  };
  const restart = () => { setMessages([]); ask.reset(); };
  const name = (p: Persona) => t(`mascots.${p}.name`, { ns: 'common' });

  return (
    <section data-fill-height className={styles.chat} aria-label={t('recommendations.ai.label')}>
      {started && (
        <>
          <header className={styles.head}>
            <ChoiceCards layout="row" aria-label={t('recommendations.ai.personaLabel')} value={current} onValueChange={setPersona} options={s.personas.map((p) => ({ value: p, label: name(p), content: <MascotSign id={p} compact /> }))} />
            <Button variant="link" size="sm" className={styles.restart} disabled={ask.isPending} onClick={restart}>{t('recommendations.ai.restart')}</Button>
          </header>
          <ol ref={feed} className={styles.feed} role="log" aria-label={t('recommendations.ai.feed')}>
            {messages.map((m, i) => <AiMessage key={m.id} message={m} onAsk={i === messages.length - 1 && !ask.isPending && !out ? send : undefined} />)}
            {ask.isPending && <Thinking persona={current} />}
            {ask.isError && (
              <li role="alert" className={styles.error}>
                {t(ask.error instanceof MascotLost ? 'recommendations.ai.lost' : 'recommendations.ai.failed')}
                <Button size="sm" onClick={() => ask.variables && run(ask.variables)}>{t('retry', { ns: 'common' })}</Button>
              </li>
            )}
          </ol>
        </>
      )}
      {(!started || leaving) && <ChatHello personas={s.personas} current={current} onPersona={setPersona} onStart={send} disabled={out} leaving={started} />}
      <Composer ref={composer} onSend={send} busy={ask.isPending} out={out} maxLength={s.max_text_chars} note={s.limit != null && s.remaining != null ? t('recommendations.ai.remaining', { count: s.remaining, limit: s.limit }) : undefined} />
    </section>
  );
}
