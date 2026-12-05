import { OperationsPanel, ProvidersPanel, QuarantinePanel } from '../../features/catalog';

export function CatalogPage() {
  return (
    <>
      <ProvidersPanel />
      <QuarantinePanel />
      <OperationsPanel />
    </>
  );
}
