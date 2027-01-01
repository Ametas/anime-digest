import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Cover, OverlayButton } from '@anime-hub/ui';
import type { ReactNode } from 'react';
import { Link } from 'react-router';
import { glyphOf, titlePath } from '../diary';
import { mediaOf } from '../media';
import styles from './CharacterInfo.module.css';

type Character = components['schemas']['CharacterCard'];
type Voice = components['schemas']['CharacterVoice'];
type Title = components['schemas']['TitleBrief'];

/** Портрет персонажа или человека: имя написано рядом. */
function Portrait({ item, className }: { item: { id: number; name: string; image_url?: string | null }; className?: string }) {
  return <Cover src={item.image_url} seed={item.id} glyph={glyphOf(item.name)} className={className} />;
}

/** Строка, которая целиком ведёт на страницу аниме. */
function TitleRow({ title, label, portrait, children }: { title: Title; label: string; portrait: ReactNode; children: ReactNode }) {
  return (
    <li>
      {portrait}
      <div>{children}</div>
      <OverlayButton asChild aria-label={label}>
        <Link to={titlePath(title.id, title.slug, mediaOf(title))} />
      </OverlayButton>
    </li>
  );
}

/** Сэйю и его другие главные роли; роль ведёт на страницу аниме. `titles` — аниме персонажа: голосов бывает несколько, и подписано, где чей. */
function VoiceBlock({ voice, titles }: { voice: Voice; titles: Title[] }) {
  const { t } = useTranslation('site');
  const here = titles.filter((title) => voice.title_ids.includes(title.id)).map((title) => title.name);
  return (
    <section className={styles.voice} aria-label={voice.name}>
      <header className={styles.person}>
        <Portrait item={voice} className={styles.face} />
        <div>
          <p className={styles.muted}>{t('titlePage.characters.voice')}</p>
          <h2>{voice.name}</h2>
          {voice.name_ja && <p className={styles.muted} lang="ja">{voice.name_ja}</p>}
          {here.length > 0 && <p className={styles.muted}>{t('titlePage.characters.voiceTitles', { titles: here.join(', ') })}</p>}
        </div>
      </header>
      {voice.roles.length > 0 && (
        <>
          <h3>{t('titlePage.characters.roles')}</h3>
          <ul className={styles.roles}>
            {voice.roles.map((r) => (
              <TitleRow
                key={r.character_id}
                title={r.title}
                label={t('titlePage.characters.role', { name: r.name, title: r.title.name })}
                portrait={<Portrait item={{ id: r.character_id, name: r.name, image_url: r.image_url }} className={styles.face} />}
              >
                <p className={styles.role}>{r.name}</p>
                <p className={styles.muted}>{r.title.name}</p>
              </TitleRow>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

/**
 * Всё о персонаже: общее содержимое шторки и страницы. `heading` — имя на странице (у шторки оно в заголовке). Описание закрыто, пока его не попросят:
 * в нём часто раскрывают сюжет.
 */
export function CharacterInfo({ character: c, heading }: { character: Character; heading?: ReactNode }) {
  const { t } = useTranslation('site');
  return (
    <div className={styles.root}>
      <div className={styles.top}>
        <Portrait item={c} />
        <div>
          {heading}
          {c.name_orig !== c.name && <p className={styles.orig}>{c.name_orig}</p>}
          {c.name_ja && <p className={styles.muted} lang="ja">{c.name_ja}</p>}
        </div>
      </div>
      {c.description && (
        <Accordion type="single" collapsible>
          <AccordionItem value="about" title={t('titlePage.characters.about')}><p className={styles.about}>{c.description}</p></AccordionItem>
        </Accordion>
      )}
      <section className={styles.voice}>
        <h2>{t('titlePage.characters.titles')}</h2>
        <ul className={styles.roles}>
          {c.titles.map((title) => (
            <TitleRow key={title.id} title={title} label={title.name} portrait={<Cover src={title.poster_url} seed={title.id} glyph={glyphOf(title.name)} className={styles.face} />}>
              <p className={styles.role}>{title.name}</p>
              {title.year != null && <p className={styles.muted}>{title.year}</p>}
            </TitleRow>
          ))}
        </ul>
      </section>
      {c.voices.map((v) => <VoiceBlock key={v.id} voice={v} titles={c.titles} />)}
    </div>
  );
}
