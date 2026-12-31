import { useTranslation } from '@anime-hub/i18n';
import { Button, MicrophoneIcon, Sheet, useSheetClosing } from '@anime-hub/ui';
import { useState } from 'react';
import { useLocation } from 'react-router';
import { useSpeechStatus } from './recognizer';
import { SpeechForm } from './SpeechForm';

export type Destination =
  | { kind: 'search'; min: number; max: number; apply: (text: string) => void }
  | { kind: 'note'; current: string; max: number; apply: (text: string) => void };

export function VoiceInput(props: Destination) {
  const location = useLocation();
  return <VoiceButton key={location.key} {...props} />;
}

function VoiceButton(props: Destination) {
  const { t } = useTranslation('site');
  const status = useSpeechStatus();
  const closing = useSheetClosing();
  const [open, setOpen] = useState(false);
  if (!status.data || closing) return null;
  const title = t(props.kind === 'search' ? 'speech.search' : 'speech.note');
  const close = () => setOpen(false);
  return (
    <>
      <Button size="icon" aria-label={title} title={title} aria-haspopup="dialog" onClick={() => setOpen(true)}><MicrophoneIcon /></Button>
      <Sheet open={open} onOpenChange={close} title={title} size="narrow" closeLabel={t('close', { ns: 'common' })}>
        {open && <SpeechForm status={status.data} destination={props} close={close} />}
      </Sheet>
    </>
  );
}
