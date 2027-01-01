import { describe, expect, it } from 'vitest';
import site from '../../../locales/ru/site.json';
import { eyesOf } from './eyeGlow';
import { faceOf } from './MascotSign';
import { isMascotChoice, isPoseChoice, MASCOTS, nextChange, pickMascot, pickPose, poseAt, thumbOf } from './mascots';

describe('фоновые маскоты', () => {
  it('у каждого, кто пишет посты, есть портрет и свой цвет', () => {
    for (const id of ['aya', 'kai', 'rei', 'yuki'] as const) {
      expect(faceOf(id), id).toMatch(/\.webp/);
      expect(eyesOf(id)?.color, id).toMatch(/^#/);
    }
  });

  it('список собирается из общей библиотеки контуров: сначала авторы дайджеста, у каждого есть имя', () => {
    const ids = MASCOTS.map((m) => m.id);
    expect(ids.slice(0, 4)).toEqual(['aya', 'kai', 'rei', 'yuki']);
    expect(ids.length).toBeGreaterThan(4);
    const names = site.look.mascot.names as Record<string, string>;
    for (const m of MASCOTS) {
      expect(names[m.id], m.id).toBeTruthy();
      expect(thumbOf(m), m.id).toContain('/thumbs/');
      for (const p of m.poses) expect(p.url).toMatch(/\.webp/);
    }
  });

  it('у авторов дайджеста по четыре позы, у каждой есть имя и разметка глаз; у Юки с лилией глаза закрыты', () => {
    const names = site.look.mascot.poses as unknown as Record<string, Record<string, string>>;
    for (const m of MASCOTS.slice(0, 4)) {
      expect(m.poses.map((p) => p.id)[0]).toBe('base');
      expect(m.poses, m.id).toHaveLength(4);
      for (const { id } of m.poses.slice(1)) {
        expect(names[m.id]?.[id], `${m.id} ${id}`).toBeTruthy();
        expect(eyesOf(m.id, id) === null, `${m.id} ${id}`).toBe(m.id === 'yuki' && id === 'lily');
      }
    }
    expect(eyesOf('yuki', 'hourglass')?.eyes).toHaveLength(1);
    expect(eyesOf('aya', 'toast')).toMatchObject({ color: eyesOf('aya')!.color, pupil: 'slit' });
  });

  it('порядок поз: за круг показываются все, подряд не повторяется, порядок кругов разный', () => {
    const turns = Array.from({ length: 400 }, (_, i) => poseAt(4, 20_000 + i));
    turns.slice(1).forEach((p, i) => expect(p).not.toBe(turns[i]));
    const rounds = new Set<string>();
    for (let i = 0; i < turns.length; i += 4) {
      const round = turns.slice(i, i + 4);
      expect(new Set(round).size).toBe(4);
      rounds.add(round.join());
    }
    expect(rounds.size).toBeGreaterThan(10);
    expect(poseAt(1, 7)).toBe(0);
  });

  it('поза меняется каждые три часа, за день видны все четыре; закреплённая держится', () => {
    const rei = MASCOTS.find((m) => m.id === 'rei')!;
    const day = (choice: string, pose: string) => Array.from({ length: 24 }, (_, h) => pickPose(rei, choice, pose, new Date(2026, 11, 23, h, 30)).id);
    for (const choice of ['rei', 'daily']) {
      const poses = day(choice, 'auto');
      expect(new Set(poses).size).toBe(4);
      poses.slice(1).forEach((p, i) => expect(p !== poses[i], `${i + 1}:30`).toBe((i + 1) % 3 === 0));
    }
    expect(new Set(day('rei', 'glasses'))).toEqual(new Set(['glasses']));
    expect(nextChange(new Date(2026, 11, 23, 13, 5))).toEqual(new Date(2026, 11, 23, 15));
    expect(nextChange(new Date(2026, 11, 23, 23, 59))).toEqual(new Date(2026, 11, 24));
    expect(isPoseChoice('rei', 'glasses')).toBe(true);
    expect(isPoseChoice('aya', 'glasses')).toBe(false);
    expect(isPoseChoice('daily', 'glasses')).toBe(false);
    expect(isPoseChoice('daily', 'auto')).toBe(true);
  });

  it('«каждый день новый»: весь день один и тот же, в полночь по местному времени — следующий по кругу', () => {
    const morning = pickMascot('daily', new Date(2026, 11, 19, 0, 1))!;
    expect(pickMascot('daily', new Date(2026, 11, 19, 23, 59))!.id).toBe(morning.id);
    const next = pickMascot('daily', new Date(2026, 11, 20, 0, 1))!;
    const i = MASCOTS.findIndex((m) => m.id === morning.id);
    expect(next.id).toBe(MASCOTS[(i + 1) % MASCOTS.length]!.id);
  });

  it('выбранный маскот показывается всегда; неизвестный выбор не принимается', () => {
    expect(pickMascot('rei', new Date())!.id).toBe('rei');
    expect(isMascotChoice('rei')).toBe(true);
    expect(isMascotChoice('daily')).toBe(true);
    expect(isMascotChoice('nobody')).toBe(false);
    expect(isMascotChoice(3)).toBe(false);
  });
});
