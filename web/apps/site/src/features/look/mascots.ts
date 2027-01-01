/**
 * Фоновые маскоты: контуры из общей библиотеки `libs/go/mascots` (те же файлы рисует обложка утреннего дайджеста).
 * Контур — белые линии на прозрачном фоне, то есть только маска: цвет даёт акцент темы (`MascotLayer`).
 * Список собирает сборщик по файлам библиотеки (с хешем в имени, в `assets`): новый маскот — файл там и имя в переводах
 * (`look.mascot.names.<id>`, тест проверяет, что имя есть у каждого).
 * Другие позы — `poses/<id>_<поза>.webp`, их имена в `look.mascot.poses.<id>.<поза>`.
 */
const files = import.meta.glob<string>('../../../../../../libs/go/mascots/*.webp', { eager: true, query: '?url', import: 'default' });
const poseFiles = import.meta.glob<string>('../../../../../../libs/go/mascots/poses/*.webp', { eager: true, query: '?url', import: 'default' });

/** Уменьшенные контуры 200 × 300 для выбора в настройках: полные весят в десять раз больше, а показать надо сразу всех. */
const thumbs = import.meta.glob<string>('./thumbs/*.webp', { eager: true, query: '?url', import: 'default' });

/** Исходная поза есть у каждого. */
export const BASE_POSE = 'base';

export interface Pose {
  id: string;
  url: string;
}

export interface Mascot {
  id: string;
  /** Первая — исходная. */
  poses: readonly Pose[];
}

/** Картинка для выбора; уменьшенной ещё нет — берём полный контур. */
export const thumbOf = (m: Mascot): string => thumbs[`./thumbs/${m.id}.webp`] ?? m.poses[0]!.url;

const nameOf = (path: string) => path.slice(path.lastIndexOf('/') + 1, -'.webp'.length);

/** Сначала авторы дайджеста (их знают по каналу), потом остальные; внутри — по алфавиту. */
const AUTHORS = ['aya', 'kai', 'rei', 'yuki'];

export const MASCOTS: readonly Mascot[] = Object.entries(files)
  .map(([path, url]) => {
    const id = nameOf(path);
    const others = Object.entries(poseFiles)
      .filter(([file]) => nameOf(file).startsWith(`${id}_`))
      .map(([file, src]) => ({ id: nameOf(file).slice(id.length + 1), url: src }));
    return { id, poses: [{ id: BASE_POSE, url }, ...others.sort((a, b) => a.id.localeCompare(b.id))] };
  })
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

/** `auto` — поза меняется в течение дня, иначе код позы. */
export type PoseChoice = string;

export const isPoseChoice = (mascot: MascotChoice, v: unknown): v is PoseChoice =>
  v === 'auto' || Boolean(MASCOTS.find((m) => m.id === mascot)?.poses.some((p) => p.id === v));

/** Порядок поз в круге с номером `round`: перемешан и не зависит от прошлых заходов. */
function shuffled(size: number, round: number): number[] {
  const order = Array.from({ length: size }, (_, i) => i);
  let seed = Math.imul(round + 1, 0x9e3779b1) >>> 0;
  for (let i = size - 1; i > 0; i--) {
    seed = Math.imul(seed ^ (seed >>> 15), 0x85ebca6b) >>> 0;
    const j = (seed >>> 8) % (i + 1);
    [order[i], order[j]] = [order[j]!, order[i]!];
  }
  return order;
}

/** Поза номер `turn` в бесконечной череде: за круг показываются все, порядок кругов разный, подряд одна и та же не выпадает. */
export function poseAt(size: number, turn: number): number {
  if (size < 2) return 0;
  const round = Math.floor(turn / size);
  const order = shuffled(size, round);
  // стык кругов: последнюю позу прошлого круга не повторяем (сам последний элемент при этом не меняется)
  if (size > 2 && order[0] === shuffled(size, round - 1)[size - 1]) [order[0], order[1]] = [order[1]!, order[0]!];
  return order[turn - round * size]!;
}

/** Сколько часов держится поза: за день успевают показаться все. */
const POSE_HOURS = 3;

/** Поза маскота: закреплённая (только у выбранного маскота) или поза этих часов. */
export function pickPose(mascot: Mascot, choice: MascotChoice, pose: PoseChoice, now: Date): Pose {
  const pinned = choice === mascot.id ? mascot.poses.find((p) => p.id === pose) : undefined;
  const turn = dayNumber(now) * (24 / POSE_HOURS) + Math.floor(now.getHours() / POSE_HOURS);
  return pinned ?? mascot.poses[poseAt(mascot.poses.length, turn)]!;
}

/** Когда сменится поза, а в полночь и маскот дня. */
export function nextChange(now: Date): Date {
  return new Date(now.getFullYear(), now.getMonth(), now.getDate(), (Math.floor(now.getHours() / POSE_HOURS) + 1) * POSE_HOURS);
}
