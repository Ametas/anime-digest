import { useTranslation } from '@anime-hub/i18n';
import { Button, MicrophoneIcon, Sheet, useSheetClosing } from '@anime-hub/ui';
import { useState } from 'react';
import { useLocation } from 'react-router';
import { useRevision } from './preference';
import { SpeechForm } from './SpeechForm';
import { SpeechSource, useSpeechMode } from './SpeechSource';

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
  const mode = useSpeechMode();
  const closing = useSheetClosing();
  const [open, setOpen] = useState(false);
  if (closing || !mode) return null;
  const title = t(props.kind === 'search' ? 'speech.search' : 'speech.note');
  const close = () => setOpen(false);
  return (
    <>
      <Button size="icon" aria-label={title} title={title} aria-haspopup="dialog" onClick={() => setOpen(true)}><MicrophoneIcon /></Button>
      <Sheet open={open} onOpenChange={close} title={title} size="narrow" closeLabel={t('close', { ns: 'common' })}>
        {open && (
          <SpeechSource mode={mode} fallback={(state) => <p role="status">{t(state === 'broken' ? 'speech.local.recover' : 'speech.local.preparing')}</p>}>
            {(setup) => <SpeechForm setup={setup} destination={props} close={close} />}
          </SpeechSource>
        )}
      </Sheet>
    </>
  );
}
