import { useTranslation } from '@anime-hub/i18n';
import { Button, MicrophoneIcon, Progress } from '@anime-hub/ui';
import { useEffect } from 'react';
import { type SpeechSetup, useRecording } from '../../speech';
import type { Talk } from './talk';
import styles from './Commands.module.css';

interface Props {
  setup: SpeechSetup;
  talk: Talk;
  lang: string;
  disabled: boolean;
  /** Серверное распознавание: фраза сразу идёт в разбор. */
  heard: (text: string) => void;
  /** Распознано на устройстве: текст ждёт «Разобрать» и до неё никуда не уходит. */
  check: (text: string) => void;
  silent?: () => void;
}

/** Микрофон окна: кнопка, а во время записи — таймер, уровень, остановка и отмена. */
export function Microphone({ setup, talk, lang, disabled, heard, check, silent }: Props) {
  const { t } = useTranslation('site');
  const { stage, error, denied, elapsed, level, start, finish, cancel } = useRecording(setup, setup.local ? check : heard, silent);
  const active = stage !== 'ready';
  useEffect(() => {
    talk.listen(active);
    return () => talk.listen(false);
  }, [talk, active]);
  if (!active) {
    return (
      <>
        {error && <p role="alert" className={styles.voiceError}>{error} {denied && <Button size="sm" variant="link" onClick={() => void start(lang)}>{t('commands.voice.again')}</Button>}</p>}
        <Button size="icon" variant="fill" aria-label={t('commands.voice.start')} title={t('commands.voice.start')} disabled={disabled} onClick={() => void start(lang)}><MicrophoneIcon /></Button>
      </>
    );
  }
  const seconds = setup.status.max_seconds;
  return (
    <div className={styles.recording}>
      <p role="status" className={styles.status}>{t(`speech.stage.${stage}`)}</p>
      {stage === 'recording' && (
        <div className={styles.meter}>
          <span>{t('speech.timer', { elapsed, seconds })}</span>
          <Progress value={100 * level} aria-label={t('commands.voice.level')} />
        </div>
      )}
      <div className={styles.actions}>
        {stage === 'recording' && <Button variant="fill" onClick={finish}>{t('speech.finish')}</Button>}
        <Button variant="ghost" onClick={cancel}>{t('speech.cancel')}</Button>
      </div>
    </div>
  );
}
