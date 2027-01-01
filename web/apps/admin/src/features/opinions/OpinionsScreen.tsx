import { RunsPanel } from './RunsPanel';
import { StartPanel } from './StartPanel';
import { TextsPanel } from './TextsPanel';

/** «Мнение маскота» на страницах тайтлов: запуск модели, ход работы, просмотр и одобрение текстов. */
export function OpinionsScreen() {
  return (
    <>
      <StartPanel />
      <RunsPanel />
      <TextsPanel />
    </>
  );
}
