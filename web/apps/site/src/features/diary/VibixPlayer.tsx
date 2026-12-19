import type { components } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Sheet } from '@anime-hub/ui';
import { useState } from 'react';
import styles from './VibixPlayer.module.css';

type Player = components['schemas']['DiaryPlayer'];

/** Доверенный адрес приходит только из players. Внешние ссылки пользователя открываются отдельно. */
export function VibixPlayer({ player, name }: { player: Player; name: string }) {
  const { t } = useTranslation('site');
  const [open, setOpen] = useState(false);
  const [wide, setWide] = useState(false);
  const title = t('diary.link.play', { name });
  return (
    <>
      <Button variant="fill" size="sm" aria-label={title} onClick={() => { setWide(false); setOpen(true); }}>
        {t('diary.link.watchShort')}
      </Button>
      {open && (
        <Sheet open onOpenChange={setOpen} variant="popup" size={wide ? 'viewport' : 'cinema'} title={title} closeLabel={t('diary.link.closePlayer')}>
          <div className={styles.player} data-wide={wide}>
            <header className={styles.bar}>
              <strong>{name}</strong>
              <span>{t('diary.link.provider')}</span>
              <Button size="sm" aria-pressed={wide} onClick={() => setWide(!wide)}>
                {t(wide ? 'diary.link.window' : 'diary.link.cinema')}
              </Button>
            </header>
            <iframe
              className={styles.frame}
              title={title}
              src={player.iframe_url}
              sandbox="allow-scripts allow-same-origin allow-presentation"
              referrerPolicy="strict-origin"
              allow="fullscreen; picture-in-picture; encrypted-media"
              allowFullScreen
            />
          </div>
        </Sheet>
      )}
    </>
  );
}
