import { useTranslation } from '@anime-hub/i18n';
import { Badge, Chip, Panel, toast } from '@anime-hub/ui';
import { type FrameMark, type FrameTest, useMarkFrame, usePendingMarks } from './hooks';
import { shortModel } from './model';
import styles from './Frames.module.css';

const MARKS: readonly FrameMark[] = ['good', 'bad', 'never'];

/** Кадры по тайтлам с отметками. После опроса отметки закрыты, а под кадром видно, кто из моделей его выбрал и кто забраковал. */
export function FrameGrid({ test }: { test: FrameTest }) {
  const { t } = useTranslation('admin');
  const save = useMarkFrame(test.id);
  const pending = usePendingMarks();
  return test.titles.map((title) => (
    <Panel key={title.title_id} title={title.name} flow>
      <ul className={styles.grid}>
        {title.frames.map((frame, i) => {
          const mark = pending.has(frame.id) ? pending.get(frame.id) : frame.mark;
          const name = t('frames.frame', { n: i + 1, title: title.name });
          return (
            <li key={frame.id} className={styles.frame} data-mark={mark ?? undefined}>
              <img className={styles.picture} src={`/api/v1/admin/arena/frames/${test.id}/pictures/${frame.id}`} alt={name} loading="lazy" decoding="async" width={332} height={187} />
              <div className={styles.marks} role="group" aria-label={name}>
                {MARKS.map((m) => (
                  <Chip key={m} size="sm" pressed={mark === m} disabled={test.asked} onPressedChange={(on) => save.mutate({ frame: frame.id, mark: on ? m : null }, { onError: () => toast.error(t('frames.markFailed')) })}>
                    {t(`frames.mark.${m}`)}
                  </Chip>
                ))}
              </div>
              {(frame.picked_by.length > 0 || frame.unfit_by.length > 0) && (
                <div className={styles.verdicts}>
                  {frame.picked_by.map((m) => <Badge key={m} tone="ok">{t('frames.pickedBy', { model: shortModel(m) })}</Badge>)}
                  {frame.unfit_by.map((m) => <Badge key={m} tone="bad">{t('frames.unfitBy', { model: shortModel(m) })}</Badge>)}
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </Panel>
  ));
}
