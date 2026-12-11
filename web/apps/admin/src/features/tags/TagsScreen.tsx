import { useState } from 'react';
import { MetricsPanel } from './MetricsPanel';
import { ReviewPanel } from './ReviewPanel';
import { RunsPanel } from './RunsPanel';

/** Теги каталога (пилот): прогон модели на выборке, проверка вручную, метрики качества. */
export function TagsScreen() {
  const [run, setRun] = useState<number | null>(null);
  return (
    <>
      <RunsPanel selected={run} onOpen={setRun} />
      {run !== null && <MetricsPanel key={`m${run}`} runId={run} />}
      {run !== null && <ReviewPanel key={`r${run}`} runId={run} />}
    </>
  );
}
