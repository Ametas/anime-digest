import { useState } from 'react';

const KEY = 'search-recent';
const MAX = 5;

function read(): string[] {
  try {
    const parsed: unknown = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string').slice(0, MAX) : [];
  } catch {
    return [];
  }
}

/** Последние запросы помним на устройстве: удобство, не данные пользователя (хранилища может не быть — тогда список пуст). */
export function useRecent(): [string[], (query: string) => void] {
  const [recent, setRecent] = useState<string[]>(read);
  const remember = (query: string) => {
    const next = [query, ...recent.filter((x) => x.toLowerCase() !== query.toLowerCase())].slice(0, MAX);
    setRecent(next);
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch {
      // без хранилища список живёт до перезагрузки
    }
  };
  return [recent, remember];
}
