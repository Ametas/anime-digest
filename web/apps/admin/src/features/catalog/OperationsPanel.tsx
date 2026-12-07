import { useTranslation } from '@anime-hub/i18n';
import { Accordion, Panel } from '@anime-hub/ui';
import { OperationPanel } from './OperationPanel';
import { OPERATIONS } from './operations';

/** Ручные операции каталога: закрепления, отвязка тайтлов, франшизы, очистка источника. Одна панель, у каждой операции своя раскрывающаяся форма (одна открыта за раз). */
export function OperationsPanel() {
  const { t } = useTranslation('admin');
  return (
    <Panel title={t('catalog.ops.title')} aside={t('catalog.ops.aside')}>
      <Accordion type="single" collapsible>
        {OPERATIONS.map((op) => <OperationPanel key={op.key} op={op} />)}
      </Accordion>
    </Panel>
  );
}
