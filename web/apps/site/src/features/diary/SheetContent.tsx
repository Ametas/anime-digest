import { SourceCardContent, SourceFranchiseContent } from '../search';
import { FranchiseSheetContent } from './FranchiseSheet';
import { TitleSheetContent } from './TitleSheet';
import type { useOpenTitle } from './useOpenTitle';

type Props = Pick<ReturnType<typeof useOpenTitle>, 'titleId' | 'franchiseId' | 'sourceRef' | 'sourceFranchiseRef'>;

export default function SheetContent({ titleId, franchiseId, sourceRef, sourceFranchiseRef }: Props) {
  if (titleId != null) return <TitleSheetContent id={titleId} />;
  if (franchiseId != null) return <FranchiseSheetContent id={franchiseId} />;
  if (sourceRef) return <SourceCardContent {...sourceRef} />;
  if (sourceFranchiseRef) return <SourceFranchiseContent {...sourceFranchiseRef} />;
  return null;
}
