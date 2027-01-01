import { ApiError } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, MicrophoneIcon, Progress, Select, useSheetClosing } from '@anime-hub/ui';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { capture } from './capture';
import { type SpeechRecognizer, speechError, type SpeechStatus } from './recognizer';
import type { Destination } from './VoiceInput';
import styles from './Speech.module.css';

type Stage = 'ready' | 'permission' | 'recording' | 'processing' | 'preview';
interface Props { recognizer: SpeechRecognizer; local?: boolean; status: SpeechStatus; destination: Destination; close: () => void }

function useRecording({ status, recognizer, local }: Props) {
  const { t } = useTranslation('site');
  const [stage, setStage] = useState<Stage>('ready');
  const [error, setError] = useState('');
  const [text, setText] = useState('');
  const [elapsed, setElapsed] = useState(0);
  const active = useRef<AbortController | null>(null);
  const stop = useRef<() => void>(undefined);
  const closing = useSheetClosing();

  useLayoutEffect(() => {
    if (closing) active.current?.abort();
    return () => active.current?.abort();
  }, [closing]);

  function cancel() {
    active.current?.abort();
    active.current = null;
    stop.current = undefined;
    setStage('ready');
    setError('');
    setText('');
  }

  useEffect(() => {
    const hidden = () => { if (document.hidden && active.current) cancel(); };
    document.addEventListener('visibilitychange', hidden);
    window.addEventListener('pagehide', cancel);
    return () => {
      document.removeEventListener('visibilitychange', hidden);
      window.removeEventListener('pagehide', cancel);
    };
  }, []);

  async function start(lang: string) {
    if (active.current) return;
    const controller = new AbortController();
    const { signal } = controller;
    active.current = controller;
    setStage('permission');
    setError('');
    setElapsed(0);
    let timer: number | undefined;
    signal.addEventListener('abort', () => window.clearInterval(timer), { once: true });
    try {
      const pcm = await capture({
        signal, seconds: status.max_seconds, rate: status.sample_rate_hz,
        onStart: (finish) => {
          stop.current = finish;
          setStage('recording');
          const startTime = performance.now();
          timer = window.setInterval(() => setElapsed(Math.floor((performance.now() - startTime) / 1000)), 250);
        },
        onStop: () => { window.clearInterval(timer); stop.current = undefined; setStage('processing'); },
      });
      const result = await recognizer.transcribe(pcm, lang, signal);
      if (signal.aborted) return;
      if (result) { setText(result); setStage('preview'); }
      else { setError(t('speech.errors.empty')); setStage('ready'); }
    } catch (e) {
      if (signal.aborted) return;
      const reason = speechError(e);
      if (e instanceof ApiError && e.status === 429 && e.retryAfterSecs) {
        setError(t('speech.errors.wait', { seconds: e.retryAfterSecs }));
      } else {
        setError(t(local && reason === 'unavailable' ? 'speech.local.recover' : `speech.errors.${reason}`));
      }
      setStage('ready');
    } finally {
      window.clearInterval(timer);
      if (active.current === controller) { active.current = null; stop.current = undefined; }
    }
  }
  return { stage, error, elapsed, text, setText, cancel, start, finish: () => stop.current?.() };
}

function Preview({ destination, value, edit, apply }: {
  destination: Destination; value: string; edit: (text: string) => void; apply: (text: string) => void;
}) {
  const { t } = useTranslation('site');
  const search = destination.kind === 'search';
  const text = search ? value.trim().replace(/\s+/g, ' ') : value.trim();
  const current = search ? '' : destination.current.trim();
  const combined = current + '\n' + text;
  const long = (search ? text.length : Array.from(text).length) > destination.max;
  const invalid = long || text.length < (search ? destination.min : 1);
  const overflow = Boolean(current) && Array.from(combined).length > destination.max;
  return (
    <>
      <Field label={t('speech.preview')} multiline rows={4} value={value} onChange={(e) => edit(e.target.value)}
        autoComplete="off" spellCheck={false} error={long ? t('speech.limit', { max: destination.max }) : undefined} />
      {overflow && !long && <p className={styles.hint}>{t('speech.appendLimit', { max: destination.max })}</p>}
      <div className={styles.actions}>
        {current && <Button variant="fill" disabled={invalid || overflow} onClick={() => apply(combined)}>{t('speech.append')}</Button>}
        <Button variant={current ? 'outline' : 'fill'} disabled={invalid} onClick={() => apply(text)}>
          {t(search ? 'speech.find' : current ? 'speech.replace' : 'speech.insert')}
        </Button>
      </div>
    </>
  );
}

export function SpeechForm(props: Props) {
  const { status, destination, close, local } = props;
  const { t, i18n } = useTranslation('site');
  const { stage, elapsed, error, text, setText, cancel, start, finish } = useRecording(props);
  const [lang, setLang] = useState(() => status.languages.find((l) => l === i18n.language.split('-')[0]) ?? status.languages[0]!);
  const options = status.languages.map((value) => ({ value, label: t(`speech.languages.${value}`, { defaultValue: value }) }));
  return (
    <div className={styles.form}>
      {stage === 'ready' && <p className={styles.hint}>{t(local ? 'speech.local.disclosure' : 'speech.disclosure', { seconds: status.max_seconds })}</p>}
      {stage === 'ready' && <Select label={t('speech.language')} options={options} value={lang} onValueChange={setLang} />}
      <div className={styles.status} role="status">{stage !== 'ready' && t(`speech.stage.${stage}`)}</div>
      {stage === 'recording' && (
        <div className={styles.meter}>
          <span>{t('speech.timer', { elapsed, seconds: status.max_seconds })}</span>
          <Progress value={100 * elapsed / status.max_seconds} aria-label={t('speech.duration')} />
        </div>
      )}
      {error && <p role="alert">{error}</p>}
      {stage === 'preview' && <Preview destination={destination} value={text} edit={setText} apply={(result) => { destination.apply(result); close(); }} />}
      <div className={styles.actions}>
        {stage === 'ready' && <Button variant="fill" onClick={() => void start(lang)}><MicrophoneIcon />{t('speech.start')}</Button>}
        {stage === 'recording' && <Button variant="fill" onClick={finish}>{t('speech.finish')}</Button>}
        {stage === 'preview' && <Button onClick={cancel}>{t('speech.retry')}</Button>}
        <Button variant="ghost" onClick={() => { cancel(); close(); }}>{t('speech.cancel')}</Button>
      </div>
    </div>
  );
}
