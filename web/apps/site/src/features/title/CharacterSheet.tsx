import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Cover, OverlayButton, Sheet, SkeletonList } from '@anime-hub/ui';
import { Link } from 'react-router';
import { glyphOf, titlePath } from '../diary';
import { mediaOf } from '../media';
import styles from './CharacterSheet.module.css';
import { useCharacter } from './hooks';

type Voice = components['schemas']['CharacterVoice'];

/** Портрет персонажа или человека: имя написано рядом. */
function Portrait({ item, className }: { item: { id: number; name: string; image_url?: string | null }; className?: string }) {
  return <Cover src={item.image_url} seed={item.id} glyph={glyphOf(item.name)} className={className} />;
}

/** Сэйю и его другие главные роли; роль ведёт на страницу аниме. */
function VoiceBlock({ voice }: { voice: Voice }) {
  const { t } = useTranslation('site');
  return (
    <section className={styles.voice} aria-label={voice.name}>
      <header className={styles.person}>
        <Portrait item={voice} className={styles.face} />
        <div>
          <p className={styles.muted}>{t('titlePage.characters.voice')}</p>
          <h3>{voice.name}</h3>
          {voice.name_ja && <p className={styles.muted} lang="ja">{voice.name_ja}</p>}
        </div>
      </header>
      {voice.roles.length > 0 && (
        <>
          <h4>{t('titlePage.characters.roles')}</h4>
          <ul className={styles.roles}>
            {voice.roles.map((r) => (
              <li key={r.character_id}>
                <Portrait item={{ id: r.character_id, name: r.name, image_url: r.image_url }} className={styles.face} />
                <div>
                  <p className={styles.role}>{r.name}</p>
                  <p className={styles.muted}>{r.title.name}</p>
                </div>
                <OverlayButton asChild aria-label={t('titlePage.characters.role', { name: r.name, title: r.title.name })}>
                  <Link to={titlePath(r.title.id, r.title.slug, mediaOf(r.title))} />
                </OverlayButton>
              </li>
            ))}
          </ul>
        </>
      )}
    </section>
  );
}

function Content({ id }: { id: number }) {
  const { t } = useTranslation('site');
  const q = useCharacter(id);
  if (q.isPending) return <SkeletonList rows={6} aria-label={t('titlePage.characters.loading')} />;
  if (!q.data) return <p role="alert">{t('titlePage.characters.error')}</p>;
  const c = q.data;
  return (
    <div className={styles.root}>
      <div className={styles.top}>
        <Portrait item={c} />
        <div>
          {c.name_orig !== c.name && <p className={styles.orig}>{c.name_orig}</p>}
          {c.name_ja && <p className={styles.muted} lang="ja">{c.name_ja}</p>}
        </div>
      </div>
      {c.description && (
        <Accordion type="single" collapsible>
          <AccordionItem value="about" title={t('titlePage.characters.about')}><p className={styles.about}>{c.description}</p></AccordionItem>
        </Accordion>
      )}
      {c.voices.map((v) => <VoiceBlock key={v.id} voice={v} />)}
    </div>
  );
}

/** Шторка персонажа. Описание закрыто, пока его не попросят: в нём часто раскрывают сюжет. */
export function CharacterSheet({ id, name, onClose }: { id: number | null; name?: string; onClose: () => void }) {
  const { t } = useTranslation('site');
  return (
    <Sheet open={id != null} onOpenChange={(next) => { if (!next) onClose(); }} title={name ?? t('titlePage.characters.sheet')} closeLabel={t('diary.sheet.close')} size="narrow">
      {id != null && <Content key={id} id={id} />}
    </Sheet>
  );
}
