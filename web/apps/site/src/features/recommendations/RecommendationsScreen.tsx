import { useTranslation } from '@anime-hub/i18n';
import { Segmented } from '@anime-hub/ui';
import { useState } from 'react';
import { useSearchParams } from 'react-router';
import { AiChat } from './AiChat';
import { AlgoView } from './AlgoView';
import styles from './Recommendations.module.css';

const MODE = 'mode';
export type RecMode = 'algo' | 'ai';

/** Режим экрана из адреса (`?mode=ai`) и его смена: шторка тайтла и «Назад» режим не сбрасывают. */
export function useRecMode(): [RecMode, (next: RecMode) => void] {
  const [params, setParams] = useSearchParams();
  const mode: RecMode = params.get(MODE) === 'ai' ? 'ai' : 'algo';
  const set = (next: RecMode) => setParams((prev) => {
    const p = new URLSearchParams(prev);
    if (next === 'ai') p.set(MODE, 'ai');
    else p.delete(MODE);
    return p;
  });
  return [mode, set];
}

/**
 * Экран рекомендаций в двух режимах: подбор алгоритмом и чат с ИИ-маскотом (`useRecMode`).
 * Открытый однажды чат остаётся смонтированным (скрыт), чтобы разговор не пропадал при переключении режима.
 */
export function RecommendationsScreen() {
  const { t } = useTranslation('site');
  const [mode, setMode] = useRecMode();
  const [chatOpened, setChatOpened] = useState(mode === 'ai');
  const switchTo = (next: RecMode) => {
    if (next === 'ai') setChatOpened(true);
    setMode(next);
  };
  return (
    <div className={styles.screen}>
      <Segmented
        className={styles.mode}
        aria-label={t('recommendations.modeLabel')}
        value={mode}
        onValueChange={switchTo}
        options={[{ value: 'algo', label: t('recommendations.mode.algo') }, { value: 'ai', label: t('recommendations.mode.ai') }]}
      />
      {mode === 'algo' && <AlgoView />}
      {chatOpened && <div hidden={mode !== 'ai'}><AiChat active={mode === 'ai'} /></div>}
    </div>
  );
}
