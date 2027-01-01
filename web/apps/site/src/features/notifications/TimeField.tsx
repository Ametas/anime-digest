import { Field } from '@anime-hub/ui';
import { useEffect, useRef, useState } from 'react';

/** Сколько ждать после правки: время набирают по цифре и крутят стрелками, каждое промежуточное значение сохранять незачем. */
const PAUSE = 700;

/** Время, которое сохраняется само: после паузы, по уходу из поля или вместе с закрытием настроек. Стёртое наполовину возвращается к прежнему. */
export function TimeField({ label, value, onSave }: { label: string; value: string; onSave: (value: string) => void }) {
  const [draft, setDraft] = useState<string | null>(null);
  const flush = useRef(() => {});
  useEffect(() => {
    flush.current = () => { if (draft && draft !== value) onSave(draft); };
  });
  useEffect(() => {
    if (!draft) return;
    const id = setTimeout(() => { flush.current(); setDraft(null); }, PAUSE);
    return () => clearTimeout(id);
  }, [draft]);
  useEffect(() => () => flush.current(), []);
  return <Field type="time" label={label} hideLabel value={draft ?? value} onChange={(e) => setDraft(e.target.value)} onBlur={() => { flush.current(); setDraft(null); }} />;
}
