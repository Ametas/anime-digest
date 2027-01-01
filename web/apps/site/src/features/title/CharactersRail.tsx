import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Carousel, Cover, OverlayButton } from '@anime-hub/ui';
import { useId } from 'react';
import { glyphOf } from '../diary';
import { CharacterSheet } from './CharacterSheet';
import { useCharacters, useOpenCharacter } from './hooks';
import styles from './TitleScreen.module.css';

type Character = components['schemas']['CharacterBrief'];

function CharacterCard({ character, onOpen }: { character: Character; onOpen: () => void }) {
  return (
    <li className={styles.card}>
      <div data-zoom className={styles.cardCover}>
        <Cover src={character.image_url} seed={character.id} glyph={glyphOf(character.name)} />
      </div>
      <p className={styles.cardName}>{character.name}</p>
      {character.voices.length > 0 && <p className={styles.cardMeta}>{character.voices.map((v) => v.name).join(', ')}</p>}
      <OverlayButton aria-label={character.name} aria-haspopup="dialog" onClick={onOpen} />
    </li>
  );
}

/** Главные герои с именами сэйю; нажатие открывает персонажа. Пока список не собран или он пуст — блока нет. */
export function CharactersRail({ titleId }: { titleId: number }) {
  const { t } = useTranslation('site');
  const heading = useId();
  const items = useCharacters(titleId).data?.items ?? [];
  const [opened, open] = useOpenCharacter();
  return (
    <>
      {items.length > 0 && (
        <section className={styles.rail} aria-labelledby={heading}>
          <header className={styles.railHead}><h2 id={heading}>{t('titlePage.characters.title')}</h2></header>
          <Carousel label={t('titlePage.characters.title')} prevLabel={t('diary.strip.prev')} nextLabel={t('diary.strip.next')}>
            {items.map((c) => <CharacterCard key={c.id} character={c} onOpen={() => open(c.id)} />)}
          </Carousel>
        </section>
      )}
      <CharacterSheet id={opened} name={items.find((c) => c.id === opened)?.name} onClose={() => open(null)} />
    </>
  );
}
