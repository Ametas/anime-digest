import { Accordion } from '@anime-hub/ui';
import { OperationPanel } from './OperationPanel';
import { OPERATIONS } from './operations';

/** Правка связей вручную: закрепления, отвязка тайтлов, франшизы. У каждой операции своя раскрывающаяся форма (одна открыта за раз). Очистка источника — в карточке самого источника. */
export function OperationsPanel() {
  return (
    <Accordion type="single" collapsible>
      {OPERATIONS.filter((op) => op.key !== 'purge').map((op) => <OperationPanel key={op.key} op={op} />)}
    </Accordion>
  );
}
