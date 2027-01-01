import { useTranslation } from '@anime-hub/i18n';
import { Button, MicrophoneIcon, Sheet, useSheetClosing } from '@anime-hub/ui';
import { lazy, Suspense, useState } from 'react';
import { useLocation } from 'react-router';
import { supportsCapture } from './capture';
import { useMode, useRevision } from './preference';
import { serverRecognizer, useSpeechStatus } from './recognizer';
import { SpeechForm } from './SpeechForm';
import { useDeviceAllowed } from './useDeviceAllowed';

const DeviceForm = lazy(async () => ({ default: (await import('./DeviceForm')).DeviceForm }));

export type Destination =
  | { kind: 'search'; min: number; max: number; apply: (text: string) => void }
  | { kind: 'note'; current: string; max: number; apply: (text: string) => void };

export function VoiceInput(props: Destination) {
  const location = useLocation();
  const revision = useRevision();
  return <VoiceButton key={location.key + ':' + revision} {...props} />;
}

function VoiceButton(props: Destination) {
  const { t } = useTranslation('site');
  const local = useMode() !== 'server';
  const allowed = useDeviceAllowed();
  const status = useSpeechStatus(!local);
  const closing = useSheetClosing();
  const [open, setOpen] = useState(false);
  // Режим выключили в админке: человек выбрал не отправлять звук, поэтому на сервер сами не переключаем.
  if (closing || !supportsCapture() || (local ? !allowed : !status.data)) return null;
  const title = t(props.kind === 'search' ? 'speech.search' : 'speech.note');
  const close = () => setOpen(false);
  return (
    <>
      <Button size="icon" aria-label={title} title={title} aria-haspopup="dialog" onClick={() => setOpen(true)}><MicrophoneIcon /></Button>
      <Sheet open={open} onOpenChange={close} title={title} size="narrow" closeLabel={t('close', { ns: 'common' })}>
        {open && (local
          ? <Suspense fallback={<p role="status">{t('speech.local.preparing')}</p>}><DeviceForm destination={props} close={close} /></Suspense>
          : <SpeechForm status={status.data!} destination={props} close={close} recognizer={serverRecognizer} />)}
      </Sheet>
    </>
  );
}
