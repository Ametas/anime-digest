import { useTranslation } from '@anime-hub/i18n';
import { Button } from '@anime-hub/ui';
import type { components } from '@anime-hub/api/site';
import { useAddToDiary } from '../search';
import { useOpenTitle } from './useOpenTitle';
import styles from './TitleSheet.module.css';

type Member = components['schemas']['FranchiseTitle'];

/** Состав франшизы в порядке выхода: у тайтлов из дневника — статус (по названию открывается их шторка), у остальных — «В дневник». */
export function FranchiseMembers({ members, currentId }: { members: Member[]; currentId?: number }) {
  const { t } = useTranslation('site');
  const add = useAddToDiary();
  const { openTitle } = useOpenTitle();
  return (
    <ul className={styles.members}>
      {members.map((m) => {
        const meta = [m.kind ? t(`diary.kind.${m.kind}`, { defaultValue: m.kind.toUpperCase() }) : null, m.year].filter(Boolean).join(' · ');
        return (
          <li key={m.id} className={m.id === currentId ? styles.current : undefined}>
            {m.status ? (
              <Button variant="link" className={styles.go} aria-current={m.id === currentId ? 'true' : undefined} onClick={() => openTitle(m.id)}>
                <b>{m.name}</b><small>{meta}</small>
              </Button>
            ) : (
              <div className={styles.go}><b>{m.name}</b><small>{meta}</small></div>
            )}
            {m.status ? <small>{t(`diary.status.${m.status}`).toLowerCase()}</small>
              : <Button size="sm" aria-label={t('schedule.addNamed', { name: m.name })} loading={add.isPending && add.variables?.kind === 'title' && add.variables.id === m.id} onClick={() => add.mutate({ kind: 'title', id: m.id })}>{t('schedule.add')}</Button>}
          </li>
        );
      })}
    </ul>
  );
}
