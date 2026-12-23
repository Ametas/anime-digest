import { describe, expect, it } from 'vitest';
import site from '../../../locales/ru/site.json';
import { eyesOf } from './eyeGlow';
import { faceOf } from './MascotSign';
import { isMascotChoice, MASCOTS, pickMascot } from './mascots';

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
      expect(m.url).toMatch(/\.webp/);
    }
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
