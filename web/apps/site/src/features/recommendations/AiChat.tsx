import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Field, Select, Skeleton, SkeletonGroup } from '@anime-hub/ui';
import { type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { AiMessage, Thinking } from './AiMessage';
import { useAiAsk, useAiStatus } from './hooks';
import { type ChatMessage, chatHistory, type Persona } from './model';
import styles from './AiChat.module.css';

let nextId = 1;

/** Причина недоступности: нужен тариф или не подключена модель. */
function Unavailable({ reason }: { reason: string | null | undefined }) {
  const { t } = useTranslation('site');
  const key = reason === 'plan' ? 'plan' : 'model';
  return <EmptyState title={t(`recommendations.ai.off.${key}.title`)}>{t(`recommendations.ai.off.${key}.hint`)}</EmptyState>;
}

/**
 * Чат с маскотом: характер выбирается сверху, лента во всю ширину колонки, поле ввода растёт по тексту.
 * Разговор живёт только в этом экране; в вопрос уходят последние сообщения в пределах, которые сообщил API.
 */
export function AiChat() {
  const { t } = useTranslation('site');
  const status = useAiStatus();
  const ask = useAiAsk();
  const [persona, setPersona] = useState<Persona | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [text, setText] = useState('');
  const end = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const reduce = window.matchMedia?.('(prefers-reduced-motion: reduce)').matches;
    end.current?.scrollIntoView?.({ block: 'end', behavior: reduce ? 'auto' : 'smooth' });
  }, [messages.length, ask.isPending]);

  if (status.isError) return <EmptyState title={t('recommendations.off.title')}>{t('recommendations.off.hint')}</EmptyState>;
  if (!status.data) {
    // чат на своём месте: выбор характера, пара реплик, поле ввода
    return (
      <SkeletonGroup className={styles.chat} aria-label={t('recommendations.loading')}>
        <Skeleton width="14rem" height="40px" />
        <Skeleton width="min(28rem, 80%)" height="3.5rem" className={styles.skMine} />
        <Skeleton width="min(36rem, 90%)" height="6rem" />
        <Skeleton width="100%" height="5rem" className={styles.skInput} />
      </SkeletonGroup>
    );
  }
  const s = status.data;
  if (!s.available) return <Unavailable reason={s.reason} />;
  const current = persona ?? s.personas[0] ?? 'coquette';
  const out = s.remaining === 0;

  const send = () => {
    const question = text.trim();
    if (!question || ask.isPending || out) return;
    const history = chatHistory(messages, s.max_history);
    setMessages((m) => [...m, { id: nextId++, role: 'user', text: question }]);
    setText('');
    ask.mutate(
      { text: question, persona: current, history },
      { onSuccess: (reply) => setMessages((m) => [...m, { id: nextId++, role: 'assistant', text: reply.text, picks: reply.picks, persona: current }]) },
    );
  };
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      send();
    }
  };

  return (
    <section className={styles.chat} aria-label={t('recommendations.ai.label')}>
      <header className={styles.head}>
        <Select
          label={t('recommendations.ai.personaLabel')}
          hideLabel
          options={s.personas.map((p) => ({ value: p, label: t(`recommendations.ai.persona.${p}.name`) }))}
          value={current}
          onValueChange={(v) => setPersona(v as Persona)}
        />
        <span className={styles.about}>{t(`recommendations.ai.persona.${current}.about`)}</span>
        {s.limit != null && s.remaining != null && <span className={styles.left}>{t('recommendations.ai.remaining', { count: s.remaining, limit: s.limit })}</span>}
      </header>
      <ol className={styles.feed} role="log" aria-label={t('recommendations.ai.feed')}>
        {messages.length === 0 && <li className={styles.hello}>{t('recommendations.ai.hello')}</li>}
        {messages.map((m) => <AiMessage key={m.id} message={m} />)}
        {ask.isPending && <Thinking />}
        {ask.isError && <li role="alert" className={styles.error}>{t('recommendations.ai.failed')}</li>}
      </ol>
      <div ref={end} />
      <form className={styles.composer} onSubmit={(e) => { e.preventDefault(); send(); }}>
        <Field
          multiline
          autoGrow
          hideLabel
          className={styles.input}
          label={t('recommendations.ai.input')}
          placeholder={out ? t('recommendations.ai.out') : t('recommendations.ai.placeholder')}
          value={text}
          maxLength={s.max_text_chars}
          disabled={out}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={onKey}
        />
        <Button type="submit" disabled={!text.trim() || out} loading={ask.isPending}>{t('recommendations.ai.send')}</Button>
      </form>
    </section>
  );
}
