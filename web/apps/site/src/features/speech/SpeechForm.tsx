import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, MicrophoneIcon, Progress, Select } from '@anime-hub/ui';
import { useState } from 'react';
import type { SpeechSetup } from './SpeechSource';
import { useRecording } from './useRecording';
import type { Destination } from './VoiceInput';
import styles from './Speech.module.css';

interface Props { setup: SpeechSetup; destination: Destination; close: () => void }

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
  const { setup, destination, close } = props;
  const { status, local } = setup;
  const { t, i18n } = useTranslation('site');
  // распознанный текст ждёт проверки: дальше он уходит только по кнопке
  const [text, setText] = useState<string>();
  const { elapsed, error, start, finish, ...recording } = useRecording(setup, setText);
  const stage = text == null ? recording.stage : 'preview';
  const cancel = () => { recording.cancel(); setText(undefined); };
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
      {text != null && <Preview destination={destination} value={text} edit={setText} apply={(result) => { destination.apply(result); close(); }} />}
      <div className={styles.actions}>
        {stage === 'ready' && <Button variant="fill" onClick={() => void start(lang)}><MicrophoneIcon />{t('speech.start')}</Button>}
        {stage === 'recording' && <Button variant="fill" onClick={finish}>{t('speech.finish')}</Button>}
        {stage === 'preview' && <Button onClick={cancel}>{t('speech.retry')}</Button>}
        <Button variant="ghost" onClick={() => { cancel(); close(); }}>{t('speech.cancel')}</Button>
      </div>
    </div>
  );
}
