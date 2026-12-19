import { CoveragePanel, FeaturesPanel, OperationsPanel, ProvidersPanel, QuarantinePanel, VibixPanel } from '../../features/catalog';

export function CatalogPage() {
  return (
    <>
      <ProvidersPanel />
      <VibixPanel />
      <FeaturesPanel />
      <CoveragePanel />
      <QuarantinePanel />
      <OperationsPanel />
    </>
  );
}
