import type { CommandLang } from './talk';

/** Образцы фраз. Это ввод для грамматики команд, а не подписи: язык у них команд, а не интерфейса, поэтому в словаре сайта им не место. */
export const EXAMPLES: Record<CommandLang, readonly string[]> = {
  ru: ['Ещё две серии Фрирен', 'Магическую битву до конца, оценка девять', 'Ковбоя Бибопа в планы'],
  en: ['Two more episodes of Frieren', 'Finished Jujutsu Kaisen, rate it nine', 'Add Cowboy Bebop to my plan'],
};
