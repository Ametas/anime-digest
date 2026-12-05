import { OperationPanel } from './OperationPanel';
import { OPERATIONS } from './operations';

/** Ручные операции каталога: закрепления, отвязка тайтлов, франшизы, очистка источника. */
export function OperationsPanel() {
  return <>{OPERATIONS.map((op) => <OperationPanel key={op.key} op={op} />)}</>;
}
