import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, SendIcon } from '@anime-hub/ui';
import { type KeyboardEvent, type Ref, useState } from 'react';
import styles from './AiChat.module.css';

interface Props {
  /** Рамка поля: лента по ней знает, где кончается свободное место. */
  ref?: Ref<HTMLFormElement>;
  onSend: (question: string) => void;
  /** Маскот отвечает: писать можно, отправить нельзя. */
  busy: boolean;
  /** Вопросы на сегодня закончились. */
  out: boolean;
  maxLength: number;
  /** Мелкая строка под полем: сколько вопросов осталось. */
  note?: string;
}

/** Поле ввода чата: одна рамка на текст и круглую кнопку, прижато к низу экрана. Enter отправляет, Shift+Enter переносит строку. */
export function Composer({ ref, onSend, busy, out, maxLength, note }: Props) {
  const { t } = useTranslation('site');
  const [text, setText] = useState('');
  const send = () => {
    const question = text.trim();
    if (!question || busy || out) return;
    onSend(question);
    setText('');
  };
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      send();
    }
  };
  return (
    <form ref={ref} className={styles.composer} onSubmit={(e) => { e.preventDefault(); send(); }}>
      <div className={styles.box}>
        <Field
          multiline
          autoGrow
          bare
          hideLabel
          className={styles.input}
          label={t('recommendations.ai.input')}
          placeholder={t(out ? 'recommendations.ai.out' : 'recommendations.ai.placeholder')}
          value={text}
          maxLength={maxLength}
          disabled={out}
          onChange={(e) => setText(e.target.value)}
          onKeyDown={onKey}
        />
        <Button type="submit" variant="fill" size="icon" className={styles.send} aria-label={t('recommendations.ai.send')} disabled={!text.trim() || out} loading={busy}><SendIcon /></Button>
      </div>
      {note && <p className={styles.note}>{note}</p>}
    </form>
  );
}
