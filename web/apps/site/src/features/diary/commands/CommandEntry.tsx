import { ApiError, createSiteClient } from '@anime-hub/api/site';
import { useTranslation } from '@anime-hub/i18n';
import { Button, MicrophoneIcon, PencilIcon } from '@anime-hub/ui';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { preload } from '../../../preload';
import { createSession, type Session } from './session';
import styles from './CommandEntry.module.css';

const load = () => import('./CommandWindow');
const CommandWindow = lazy(async () => ({ default: (await load()).CommandWindow }));
const intent = { onPointerEnter: () => preload(load), onFocus: () => preload(load) };

/** Доступны ли команды: кому нет, API отвечает 404, и входа не видно. В ключе нет `diary`: записи в дневнике доступа не меняют. */
function useCommandAccess() {
  return useQuery({
    queryKey: ['commands', 'access'],
    queryFn: async ({ signal }) => {
      try {
        return (await createSiteClient().GET('/v1/me/diary/commands', { signal })).data ?? null;
      } catch (error) {
        if (error instanceof ApiError && error.status === 404) return null;
        throw error;
      }
    },
    staleTime: 5 * 60_000,
    retry: false,
  });
}

/** Вход в команды дневника: на телефоне круглая кнопка над нижним меню, на широком экране кнопка справа вверху. */
export function CommandEntry() {
  const { t, i18n } = useTranslation('site');
  const client = useQueryClient();
  const access = useCommandAccess().data;
  const [session, setSession] = useState<Session>();
  const [open, setOpen] = useState(false);
  const live = useRef<Session>(undefined);
  useEffect(() => () => live.current?.close(), []);
  if (!access) return null;
  const close = () => { live.current?.close(); setOpen(false); };
  const start = () => {
    live.current?.close();
    const lang = access.languages.find((l) => l === i18n.language.split('-')[0]) ?? access.languages[0]!;
    setSession(live.current = createSession(client, lang, () => setOpen(false)));
    setOpen(true);
  };
  const title = t(access.voice ? 'commands.entryVoice' : 'commands.entry');
  return (
    <>
      <Button variant="fill" className={styles.entry} aria-label={title} aria-haspopup="dialog" {...intent} onClick={start}>{access.voice ? <MicrophoneIcon /> : <PencilIcon />}<span className={styles.label}>{title}</span></Button>
      {session && <Suspense><CommandWindow key={session.id} session={session} access={access} open={open} close={close} /></Suspense>}
    </>
  );
}
