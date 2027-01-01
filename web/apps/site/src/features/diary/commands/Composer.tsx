import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, SendIcon } from '@anime-hub/ui';
import type { FormEvent, KeyboardEvent, Ref } from 'react';
import styles from './Commands.module.css';

interface Props {
  ref?: Ref<HTMLFormElement>;
  label: string;
  value: string;
  max: number;
  busy: boolean;
  disabled: boolean;
  change: (text: string) => void;
  send: () => void;
}

/** Поле фразы и кнопка отправки. Enter отправляет, Shift+Enter переносит строку. */
export function Composer({ ref, label, value, max, busy, disabled, change, send }: Props) {
  const { t } = useTranslation('site');
  const length = Array.from(value.trim()).length;
  const long = length > max;
  const ready = length > 0 && !long && !busy && !disabled;
  const submit = (e: FormEvent) => { e.preventDefault(); if (ready) send(); };
  const key = (e: KeyboardEvent) => { if (e.key === 'Enter' && !e.shiftKey && !e.nativeEvent.isComposing) submit(e); };
  return (
    <form ref={ref} className={styles.composer} onSubmit={submit}>
      <Field multiline autoGrow label={label} hideLabel placeholder={label} value={value} disabled={disabled} readOnly={busy} enterKeyHint="send" autoComplete="off" spellCheck={false}
        error={long ? t('speech.limit', { max }) : undefined} onChange={(e) => change(e.target.value)} onKeyDown={key} />
      <Button type="submit" size="icon" variant="fill" aria-label={t('commands.send')} loading={busy} disabled={!ready}><SendIcon /></Button>
    </form>
  );
}
