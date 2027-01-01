import { useQuery } from '@tanstack/react-query';
import { prepare, localRecognizer } from './localEngine';
import manifest from './package-manifest.json';
import { useRevision } from './preference';
import type { SourceProps } from './SpeechSource';

/** Распознавание на устройстве: сначала готовит модель, потом отдаёт её. Грузится отдельно: серверному режиму движок не нужен. */
export function DeviceSource({ fallback, children }: SourceProps) {
  const revision = useRevision();
  const ready = useQuery({
    queryKey: ['speech', 'engine', revision],
    queryFn: async () => { await prepare(); return true; },
    retry: false, gcTime: 0, networkMode: 'always', refetchOnWindowFocus: false,
  });
  return ready.data ? children({ status: manifest, recognizer: localRecognizer, local: true }) : fallback(ready.isError ? 'broken' : 'preparing');
}
