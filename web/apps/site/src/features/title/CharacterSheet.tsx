import { useTranslation } from '@anime-hub/i18n';
import { Button, Sheet, SkeletonList } from '@anime-hub/ui';
import { Link } from 'react-router';
import { CharacterInfo } from './CharacterInfo';
import { characterPath } from './characterPath';
import { useCharacter } from './hooks';

function Content({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const q = useCharacter(id);
  if (q.isPending) return <SkeletonList rows={6} aria-label={t('titlePage.characters.loading')} />;
  if (!q.data) return <p role="alert">{t('titlePage.characters.error')}</p>;
  return (
    <>
      <CharacterInfo character={q.data} />
      <Button asChild><Link to={characterPath(id, q.data.slug)}>{t('titlePage.characters.page')}</Link></Button>
    </>
  );
}

/** Шторка персонажа поверх страницы тайтла. */
export function CharacterSheet({ id, name, onClose }: { id: number | null; name?: string; onClose: () => void }) {
  const { t } = useTranslation('site');
  return (
    <Sheet open={id != null} onOpenChange={(next) => { if (!next) onClose(); }} title={name ?? t('titlePage.characters.sheet')} closeLabel={t('diary.sheet.close')} size="narrow">
      {id != null && <Content key={id} id={id} />}
    </Sheet>
  );
}
