import type { QueryClient } from '@tanstack/react-query';
import { createReaction } from './reaction';
import { createSaver } from './saver';
import { type CommandLang, createTalk } from './talk';

let opened = 0;

/** Одно открытие окна: разговор, сохранение и правила фона. Закрыли — памяти о нём нет. */
export function createSession(client: QueryClient, lang: CommandLang, onEnd: () => void) {
  const talk = createTalk(lang);
  const saver = createSaver(client);
  const reaction = createReaction(talk, saver);
  const visibility = () => {
    if (document.hidden) {
      talk.pause();
      saver.pause();
    } else {
      void talk.resume();
    }
  };
  const close = () => {
    talk.close();
    saver.close();
    reaction.close();
    document.removeEventListener('visibilitychange', visibility);
    window.removeEventListener('pagehide', leave);
  };
  // страницу, восстановленную «Назад», встречает закрытое окно, а не чужой старый разговор
  const leave = () => { close(); onEnd(); };
  document.addEventListener('visibilitychange', visibility);
  window.addEventListener('pagehide', leave);
  // `id` — ключ окна: набранный текст прошлого открытия не возвращается.
  return { id: ++opened, talk, saver, reaction, close };
}

export type Session = ReturnType<typeof createSession>;
