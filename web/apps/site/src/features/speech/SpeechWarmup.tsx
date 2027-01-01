import { useEffect } from 'react';
import { changes, useMode, useRevision } from './preference';

export function SpeechWarmup() {
  const mode = useMode();
  const revision = useRevision();
  useEffect(() => () => { changes.dispatchEvent(new Event('unload')); }, []);
  useEffect(() => {
    if (mode !== 'warm') return;
    let active = true;
    const frame = requestAnimationFrame(() => {
      void import('./localEngine').then(({ prepare }) => {
        if (active) return prepare();
      }).catch(() => { /* При открытии микрофона покажем, как восстановить модель. */ });
    });
    return () => { active = false; cancelAnimationFrame(frame); };
  }, [mode, revision]);
  return null;
}
