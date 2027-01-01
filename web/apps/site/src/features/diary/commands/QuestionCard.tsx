import { useTranslation } from '@anime-hub/i18n';
import { Button, CloseIcon } from '@anime-hub/ui';
import type { CommandQuestion, CommandRow } from './model';
import { NotFound } from './NotFound';
import { OptionRow } from './OptionRow';
import { RowHead } from './RowHead';
import type { Talk } from './talk';
import { useCommandText } from './useCommandText';
import styles from './Commands.module.css';

/** Сколько серий просили прибавить: число для «Отметить две серии» и «Ещё три». */
const countOf = ({ value, intent }: CommandQuestion) => Math.abs(intent.delta ?? intent.count ?? value ?? 0);

/** Уточнение: какой тайтл или что с ним сделать. `data-question` — по нему окно переводит фокус. */
export function QuestionCard({ question, rows, talk, busy, locked }: { question: CommandQuestion; rows: readonly CommandRow[]; talk: Talk; busy: boolean; locked: boolean }) {
  const { t } = useTranslation('site');
  const { option } = useCommandText();
  const { id, code, query, choices, options, more } = question;
  const only = choices.length ? options[0] : undefined;
  const count = countOf(question);
  const text = t(`commands.question.${code}`, { query: query ?? '', value: question.value ?? '', count });
  const targets = question.rows.flatMap((r) => rows.find((x) => x.id === r) ?? []);
  return (
    <section className={styles.card} data-question={id} aria-label={text} inert={locked}>
      <div className={styles.head}>
        <p className={styles.question}>{text}</p>
        <div className={styles.corner}><Button size="iconSm" variant="ghost" aria-label={t('commands.dismiss')} disabled={busy} onClick={() => talk.dismiss(id)}><CloseIcon /></Button></div>
      </div>
      {only && <RowHead small title={only} meta={option(only)} />}
      {choices.length > 0 && (
        <div className={styles.actions}>
          {choices.map((choice, i) => (
            <Button key={choice} size="sm" variant={i === 0 ? 'fill' : 'outline'} disabled={busy} onClick={() => void talk.edit({ id, choice })}>{t(`commands.choice.${choice}`, { count, value: question.value ?? '' })}</Button>
          ))}
        </div>
      )}
      {!choices.length && options.length > 0 && (
        <ul className={styles.options}>
          {options.map((o) => <OptionRow key={o.title_id} name={o.display_name} meta={option(o)} image={o.image_url} seed={o.title_id} disabled={busy} choose={() => void talk.edit({ id, select: { title_id: o.title_id } })} />)}
        </ul>
      )}
      {targets.length > 0 && (
        <div className={styles.actions}>
          {targets.map((row) => <Button key={row.id} size="sm" disabled={busy} onClick={() => void talk.assign(question, row.id)}>{row.display_name}</Button>)}
        </div>
      )}
      {code === 'not_found' && <NotFound question={question} talk={talk} busy={busy} />}
      {more && <p className={styles.meta}>{t('commands.more')}</p>}
    </section>
  );
}
