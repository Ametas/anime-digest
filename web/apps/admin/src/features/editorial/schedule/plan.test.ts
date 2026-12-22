import { describe, expect, it } from 'vitest';
import { addTo, dayLoad, fromClock, isoDay, loadTone, moveTo, neighbours, onDay, replace, type RubricPlan, type SchedulePlan, standard, toClock, weekLoad } from './plan';

const rubric = (name: RubricPlan['rubric'], extra: Partial<RubricPlan> = {}): RubricPlan =>
  ({ rubric: name, mode: 'moderated', weekdays: [2], publish_minute: 1140, author: null, model: null, topics_target: 5, topics_auto: false, ...extra });
const plan = (rubrics: RubricPlan[], mode: SchedulePlan['digest']['mode'] = 'moderated'): SchedulePlan => ({ digest: { mode, publish_minute: 540 }, paused_until: null, reactions: 'sometimes', rubrics });

describe('план недели', () => {
  it('в загрузку идут дайджест и только включённые рубрики', () => {
    const p = plan([rubric('news', { weekdays: [2, 5] }), rubric('details', { mode: 'manual' })]);
    expect(weekLoad(p)).toEqual([1, 2, 1, 1, 2, 1, 1]);
    expect(dayLoad(plan([], 'manual'), 2)).toBe(0);
    expect(onDay(p, 2).map((r) => r.rubric)).toEqual(['details', 'news']);
  });

  it('замена, перенос и добавление не создают повторов и включают рубрику', () => {
    const p = plan([rubric('news'), rubric('hidden', { weekdays: [3], mode: 'manual' })]);
    const replaced = replace(p, 'news', 'hidden', 2);
    expect(replaced.rubrics.map((r) => [r.rubric, r.weekdays, r.mode])).toEqual([['news', [], 'moderated'], ['hidden', [2, 3], 'moderated']]);
    expect(addTo(replaced, 'hidden', 2)).toEqual(replaced);
    // перенос на занятый этой же рубрикой день просто освобождает прежний
    expect(moveTo(replaced, 'hidden', 2, 3).rubrics[1]!.weekdays).toEqual([3]);
    expect(moveTo(p, 'hidden', 3, 7).rubrics[1]).toMatchObject({ weekdays: [7], mode: 'manual' });
  });

  it('видит посты, которые выходят почти одновременно', () => {
    const early = rubric('news', { publish_minute: 570 });
    const p = plan([early, rubric('details'), rubric('hidden', { publish_minute: 1160 }), rubric('focus', { mode: 'manual' })]);
    expect(neighbours(p, 2, early)).toEqual(['digest']);
    expect(neighbours(p, 2, p.rubrics[1]!)).toEqual(['hidden']);
    expect(neighbours(p, 2, p.rubrics[3]!)).toEqual([]);
  });

  it('стандартная неделя меняет только дни и время', () => {
    const p = plan([rubric('news', { weekdays: [], publish_minute: 600, author: 'Ая', mode: 'auto' })]);
    const next = standard(p, [{ rubric: 'news', needs_model: true, stock: null, proposed: null, search: null, today: null, standard_weekdays: [2, 5], standard_minute: 840 }]);
    expect(next.rubrics[0]).toEqual({ rubric: 'news', weekdays: [2, 5], publish_minute: 840, author: 'Ая', mode: 'auto', model: null, topics_target: 5, topics_auto: false });
  });

  it('время, день недели и оценка нагрузки', () => {
    expect([toClock(545), fromClock('09:05'), fromClock('9')]).toEqual(['09:05', 545, null]);
    expect([isoDay('2026-12-21'), isoDay('2026-12-27')]).toEqual([1, 7]);
    expect([loadTone(3, 3), loadTone(20, 18), loadTone(4, 3)]).toEqual(['normal', 'warn', 'bad']);
  });
});
