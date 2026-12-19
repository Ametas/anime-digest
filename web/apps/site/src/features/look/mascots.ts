/**
 * Фоновые маскоты: контуры из общей библиотеки `libs/go/mascots` (те же файлы рисует обложка утреннего дайджеста).
 * Контур — белые линии на прозрачном фоне, то есть только маска: цвет даёт акцент темы (`MascotLayer`).
 * Список собирает сборщик по файлам библиотеки (с хешем в имени, в `assets`): новый маскот — файл там и имя в переводах
 * (`look.mascot.names.<id>`, тест проверяет, что имя есть у каждого).
 */
const files = import.meta.glob<string>('../../../../../../libs/go/mascots/*.webp', { eager: true, query: '?url', import: 'default' });

export interface Mascot {
  id: string;
  url: string;
}

/** Сначала авторы дайджеста (их знают по каналу), потом остальные; внутри — по алфавиту. */
const AUTHORS = ['aya', 'kai', 'rei', 'yuki'];

export const MASCOTS: readonly Mascot[] = Object.entries(files)
  .map(([path, url]) => ({ id: path.slice(path.lastIndexOf('/') + 1, -'.webp'.length), url }))
  .sort((a, b) => Number(!AUTHORS.includes(a.id)) - Number(!AUTHORS.includes(b.id)) || a.id.localeCompare(b.id));

/** `daily` — каждый день новый маскот (один и тот же весь день и на всех вкладках). */
export type MascotChoice = string;

export const isMascotChoice = (v: unknown): v is MascotChoice => v === 'daily' || MASCOTS.some((m) => m.id === v);

/** Номер дня по местной дате: смена маскота в полночь пользователя, а не по UTC. */
function dayNumber(now: Date): number {
  return Math.floor(Date.UTC(now.getFullYear(), now.getMonth(), now.getDate()) / 86_400_000);
}

/** Какого маскота показать: выбранного или маскота дня по кругу. Нет файлов — `null`, слой не рисуется. */
export function pickMascot(choice: MascotChoice, now: Date): Mascot | null {
  if (MASCOTS.length === 0) return null;
  const chosen = MASCOTS.find((m) => m.id === choice);
  return chosen ?? MASCOTS[dayNumber(now) % MASCOTS.length]!;
}
