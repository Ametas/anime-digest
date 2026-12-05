import { FeaturesPanel, OperationsPanel, ProvidersPanel, QuarantinePanel } from '../../features/catalog';

export function CatalogPage() {
  return (
    <>
      <ProvidersPanel />
      <FeaturesPanel />
      <QuarantinePanel />
      <OperationsPanel />
    </>
  );
}
