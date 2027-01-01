import { useTranslation } from '@anime-hub/i18n';
import { useQuery } from '@tanstack/react-query';
import { prepare, localRecognizer } from './localEngine';
import manifest from './package-manifest.json';
import { useRevision } from './preference';
import { SpeechForm } from './SpeechForm';
import type { Destination } from './VoiceInput';

export function DeviceForm({ destination, close }: { destination: Destination; close: () => void }) {
  const { t } = useTranslation('site');
  const revision = useRevision();
  const ready = useQuery({
    queryKey: ['speech', 'engine', revision],
    queryFn: async () => { await prepare(); return true; },
    retry: false, gcTime: 0, networkMode: 'always', refetchOnWindowFocus: false,
  });
  if (!ready.data) return <p role="status">{t(ready.isError ? 'speech.local.recover' : 'speech.local.preparing')}</p>;
  return <SpeechForm status={manifest} destination={destination} close={close} recognizer={localRecognizer} local />;
}
