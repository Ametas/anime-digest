import { useEffect } from 'react';
import { changes, useMode, useRevision } from './preference';
import { useDeviceAllowed } from './useDeviceAllowed';

export function SpeechWarmup() {
  const warm = useMode() === 'warm';
  const allowed = useDeviceAllowed();
  const revision = useRevision();
  useEffect(() => () => { changes.dispatchEvent(new Event('unload')); }, []);
  useEffect(() => {
    if (!warm || !allowed) return;
    let active = true;
    const frame = requestAnimationFrame(() => {
      void import('./localEngine').then(({ prepare }) => {
        if (active) return prepare();
      }).catch(() => { /* При открытии микрофона покажем, как восстановить модель. */ });
    });
    return () => { active = false; cancelAnimationFrame(frame); };
  }, [warm, allowed, revision]);
  return null;
}
