import { ApiError } from '@anime-hub/api/admin';
import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, Panel, toast } from '@anime-hub/ui';
import { useQueryClient } from '@tanstack/react-query';
import { type FormEvent, useState } from 'react';
import { isFilled, type Operation, type Values } from './operations';

/** Форма одной ручной операции. Опасная просит подтверждения вторым нажатием: правка полей сбрасывает подтверждение. */
export function OperationPanel({ op }: { op: Operation }) {
  const { t } = useTranslation('admin');
  const qc = useQueryClient();
  const [values, setValues] = useState<Values>({});
  const [armed, setArmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const base = `catalog.ops.${op.key}`;

  const edit = (key: string, value: string) => { setValues({ ...values, [key]: value }); setArmed(false); };

  const submit = async (e: FormEvent) => {
    e.preventDefault();
    if (op.danger && !armed) { setArmed(true); return; }
    setBusy(true);
    try {
      toast(t(`${base}.done`, await op.run(values)));
      setValues({});
      void qc.invalidateQueries({ queryKey: ['admin'] });
    } catch (err) {
      toast(err instanceof ApiError && err.detail ? `${t('catalog.ops.failed')}: ${err.detail}` : t('catalog.ops.failed'));
    } finally {
      setBusy(false);
      setArmed(false);
    }
  };

  return (
    <Panel title={t(`${base}.title`)}>
      <p>{t(`${base}.hint`)}</p>
      <form onSubmit={(e) => void submit(e)} aria-label={t(`${base}.title`)}>
        {op.fields.map((f) => (
          <Field key={f.key} label={t(`catalog.ops.field.${f.key}`)} inputMode={f.kind === 'number' ? 'numeric' : undefined} value={values[f.key] ?? ''} onChange={(e) => edit(f.key, e.target.value)} />
        ))}
        <Button type="submit" variant={op.danger ? 'danger' : 'fill'} disabled={!isFilled(op, values)} loading={busy}>
          {armed ? t('catalog.ops.confirm') : t(`${base}.submit`)}
        </Button>
      </form>
    </Panel>
  );
}
