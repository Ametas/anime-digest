import { describe, expect, it } from 'vitest';
import { createTracker, type VisitEvent } from './tracker';

function setup() {
  let clock = 0;
  const sent: VisitEvent[][] = [];
  const tracker = createTracker((events) => sent.push(events), () => clock);
  /** Прошло время; `active` — человек при этом двигал мышью. */
  const wait = (seconds: number, active = true) => {
    for (let i = 0; i < seconds; i += 1) {
      clock += 1000;
      if (active) tracker.touch();
    }
  };
  return { tracker, sent, wait };
}

describe('время на странице', () => {
  it('переход закрывает прошлую страницу и открывает новую одним отчётом', () => {
    const { tracker, sent, wait } = setup();
    tracker.open('/');
    wait(12);
    tracker.open('/diary');
    expect(sent).toEqual([
      [{ kind: 'view', path: '/' }],
      [{ kind: 'time', path: '/', seconds: 12 }, { kind: 'view', path: '/diary' }],
    ]);
  });

  it('та же страница второй раз просмотром не считается', () => {
    const { tracker, sent } = setup();
    tracker.open('/');
    tracker.open('/');
    expect(sent).toHaveLength(1);
  });

  it('скрытая вкладка и долгий простой в счёт не идут', () => {
    const { tracker, sent, wait } = setup();
    tracker.open('/');
    wait(10);
    tracker.hide();
    wait(500, false);
    tracker.show();
    wait(5);
    wait(600, false);
    tracker.touch();
    wait(3);
    tracker.hide();
    const seconds = sent.flat().reduce((sum, e) => sum + (e.kind === 'time' ? e.seconds : 0), 0);
    // 10 до ухода, 5 после, минута до признания простоя и 3 после возвращения
    expect(seconds).toBe(10 + 5 + 60 + 3);
  });

  it('полный адрес того же тайтла — не новое посещение, другой тайтл — новое', () => {
    const { tracker, sent } = setup();
    tracker.open('/anime/7');
    tracker.open('/anime/7-steins-gate');
    tracker.open('/anime/70-other');
    tracker.open('/manga/70-other');
    expect(sent.flat().filter((e) => e.kind === 'view').map((e) => e.path)).toEqual(['/anime/7', '/anime/70-other', '/manga/70-other']);
  });

  it('страницу, посчитанную до смены языка, второй раз не считает, а время на ней идёт', () => {
    const { tracker, sent, wait } = setup();
    tracker.resume('/anime/7');
    tracker.open('/anime/7');
    expect(sent).toEqual([]);
    wait(4);
    tracker.open('/');
    expect(sent).toEqual([[{ kind: 'time', path: '/anime/7', seconds: 4 }, { kind: 'view', path: '/' }]]);
  });

  it('пустых отчётов нет', () => {
    const { tracker, sent } = setup();
    tracker.report();
    tracker.open('/');
    tracker.hide();
    tracker.hide();
    expect(sent).toHaveLength(1);
  });
});
