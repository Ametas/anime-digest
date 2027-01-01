import { useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Checkbox, Field } from '@anime-hub/ui';
import { useEffect, useState } from 'react';
import type { AdminError } from '../../api';
import { type Item, type Status, useSaveText } from './hooks';
import styles from './Opinions.module.css';

interface Props {
  item: Item;
  /** Ключ строки для выбора нескольких (`useSelection`). */
  pick: string;
  selected: boolean;
  onSelect: (range: boolean) => void;
  /** Есть несохранённая правка: общее действие её бы потеряло, поэтому такой текст не выбрать. */
  onEdited: (edited: boolean) => void;
}

/** Один текст: описание, по которому он написан, сам текст с правкой, замечания проверки и решение. */
export function TextCard({ item, pick, selected, onSelect, onEdited }: Props) {
  const { t } = useTranslation(['admin', 'common']);
  const [text, setText] = useState(item.text);
  const save = useSaveText(item);
  const error = save.error as AdminError | null;
  const lang = t(`opinions.langs.${item.lang}`);
  const set = (status: Status) => save.mutate({ text, status });
  const live = item.status === 'approved';
  const changed = text !== item.text;
  const name = (m: Item['mascot']) => t(`common:mascots.${m}.name`);
  const voice = item.voice;
  const edited = (on: boolean) => { if (on !== changed) onEdited(on); };
  // карточку перерисовали с новым текстом или убрали: правки больше нет
  useEffect(() => () => onEdited(false), []); // eslint-disable-line react-hooks/exhaustive-deps
  return (
    <article className={styles.card} data-pick={pick} data-selected={selected || undefined} aria-label={`${item.name}, ${lang}`}>
      <header className={styles.head}>
        <Checkbox hideLabel label={t('opinions.bulk.pick', { name: item.name, lang })} checked={selected} disabled={changed} onCheckedChange={(_, how) => onSelect(how.range)} />
        <h4>{[item.name, item.year].filter(Boolean).join(', ')}</h4>
        <Badge tone="lav">{name(item.mascot)}</Badge>
        <Badge>{lang}</Badge>
        <span className={styles.hint}>{t('opinions.review.length', { count: text.length })}</span>
      </header>
      {voice && voice.mascot !== item.mascot && <p className={styles.hint}>{t('opinions.voice.next', { name: name(voice.mascot) })}</p>}
      {voice?.reason && <p className={styles.hint}>{t('opinions.voice.reason', { name: name(voice.mascot), reason: voice.reason })}</p>}
      {voice?.manual && <p className={styles.hint}>{t('opinions.voice.manual', { name: name(voice.mascot) })}</p>}
      {item.description && <p className={styles.about} aria-label={t('opinions.review.about')}>{item.description}</p>}
      <Field multiline autoGrow hideLabel label={t('opinions.review.text', { name: item.name, lang })} value={text} maxLength={1000} onChange={(e) => { edited(e.target.value !== item.text); setText(e.target.value); }} />
      {item.notes.length > 0 && <ul className={styles.notes} aria-label={t('opinions.review.notes')}>{item.notes.map((n) => <li key={n}>{n}</li>)}</ul>}
      {error && <p role="alert" className={styles.error}>{t('opinions.review.saveError', { detail: error.message })}</p>}
      <div className={styles.actions}>
        {!live && <Button size="sm" loading={save.isPending} onClick={() => set('approved')}>{t('opinions.review.approve')}</Button>}
        {changed && <Button size="sm" variant={live ? undefined : 'ghost'} loading={save.isPending} onClick={() => set(item.status)}>{t('opinions.review.save')}</Button>}
        {live && <Button size="sm" variant="ghost" loading={save.isPending} onClick={() => set('draft')}>{t('opinions.review.hide')}</Button>}
        {item.status === 'draft' && <Button size="sm" variant="ghost" loading={save.isPending} onClick={() => set('rejected')}>{t('opinions.review.reject')}</Button>}
      </div>
    </article>
  );
}
