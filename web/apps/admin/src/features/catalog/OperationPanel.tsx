import { ApiError } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { AccordionItem, Button, Field, FormGrid, toast } from '@anime-hub/ui';
import { useQueryClient } from '@tanstack/react-query';
import { type FormEvent, useState } from 'react';
import { isFilled, type Operation, type Values } from './operations';
import styles from './Operations.module.css';

/** Одна ручная операция — пункт списка: заголовок и пояснение видны всегда, форма открывается по нажатию. Опасная просит подтверждения вторым нажатием: правка полей сбрасывает подтверждение. */
export function OperationPanel({ op, preset }: { op: Operation; /** Поля, известные заранее: в форме их нет. */ preset?: Values }) {
  const { t } = useTranslation('admin');
  const qc = useQueryClient();
  const [typed, setValues] = useState<Values>({});
  const values = { ...typed, ...preset };
  const [armed, setArmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const base = `catalog.ops.${op.key}`;

  const edit = (key: string, value: string) => { setValues({ ...typed, [key]: value }); setArmed(false); };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (op.danger && !armed) { setArmed(true); return; }
    setBusy(true);
    try {
      toast.success(t(`${base}.done`, await op.run(values)));
      setValues({});
      void qc.invalidateQueries({ queryKey: ['admin'] });
    } catch (err) {
      toast.error(err instanceof ApiError && err.detail ? `${t('catalog.ops.failed')}: ${err.detail}` : t('catalog.ops.failed'));
    } finally {
      setBusy(false);
      setArmed(false);
    }
  };

  return (
    <AccordionItem
      value={op.key}
      title={
        <span className={styles.head}>
          <span className={styles.title}>{t(`${base}.title`)}</span>
          <span className={styles.hint}>{t(`${base}.hint`)}</span>
        </span>
      }
    >
      <FormGrid
        className={styles.form}
        onSubmit={(e) => void submit(e)}
        aria-label={t(`${base}.title`)}
        actions={
          <Button type="submit" variant={op.danger ? 'danger' : 'fill'} disabled={!isFilled(op, values)} loading={busy}>
            {armed ? t('catalog.ops.confirm') : t(`${base}.submit`)}
          </Button>
        }
      >
        {op.fields.filter((f) => preset?.[f.key] === undefined).map((f) => (
          <Field key={f.key} label={t(`catalog.ops.field.${f.key}`)} inputMode={f.kind === 'number' ? 'numeric' : undefined} value={values[f.key] ?? ''} onChange={(e) => edit(f.key, e.target.value)} />
        ))}
      </FormGrid>
    </AccordionItem>
  );
}
