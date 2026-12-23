import { useTranslation } from '@anime-hub/i18n';
import { Button, Field, FormGrid, Select } from '@anime-hub/ui';
import { useState } from 'react';
import { adminApi } from '../../api';
import { Cluster } from '../../shared/Cluster';
import { ModelPrices } from './ModelPrices';
import { connectionsPath, type Connection, type Connections, type PutConnection } from './hooks';
import styles from './Models.module.css';
import { filled, listModels, parsePrices, type PriceDraft, toDrafts } from './prices';

const PROTOCOLS = ['openai', 'messages', 'messages_bearer', 'anthropic', 'gemini'];
const isNative = (v: string) => v === 'anthropic' || v === 'gemini';

interface Props {
  current?: Connection;
  items: Connection[];
  close: () => void;
  saved: (data: Connections) => void;
}

/** Форма подключения: новое или правка. Встроенные `anthropic` и `gemini` имеют постоянные имена, остальные можно переименовать. */
export function ConnectionForm({ current, items, close, saved }: Props) {
  const { t } = useTranslation('admin');
  const [protocol, setProtocol] = useState(current?.protocol ?? 'openai');
  const [name, setName] = useState(current?.id ?? '');
  const [endpoint, setEndpoint] = useState(current?.endpoint ?? '');
  const [text, setText] = useState(current?.models.join('\n') ?? '');
  const [prices, setPrices] = useState<Record<string, PriceDraft>>(() => toDrafts(current?.prices));
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const native = isNative(protocol);
  const id = native ? protocol : name.trim();
  const models = listModels(text);
  const needKey = !current || current.endpoint !== endpoint.trim() || protocol !== current.protocol;

  // Не передаём ключ в кеш мутаций, локальное хранилище или параметры URL.
  async function send(body: PutConnection) {
    setBusy(true);
    setError('');
    try {
      const result = await adminApi.PUT(connectionsPath, { body });
      if (result.data) saved(result.data);
      else setError(t(result.response.status === 409 ? 'llm.busy' : 'llm.invalid'));
    } catch {
      setError(t('llm.failed'));
    } finally {
      setBusy(false);
    }
  }
  function submit(form: FormData) {
    if (busy) return;
    if (id !== current?.id && items.some((item) => item.id === id)) return setError(t('llm.duplicate'));
    const parsed = parsePrices(models, prices);
    if (!parsed) return setError(t('llm.prices.invalid'));
    void send({
      id, previous: current && current.id !== id ? current.id : null, protocol, endpoint, models, prices: parsed,
      api_key: String(form.get('secret') ?? '').trim() || null, remove: false,
    });
  }

  if (confirm && current) return (
    <>
      <p>{t('llm.confirm', { name: current.id })}</p>
      <Cluster>
        <Button variant="danger" loading={busy}
          onClick={() => void send({ id: current.id, protocol: current.protocol, endpoint, models: [], api_key: null, remove: true })}>{t('llm.remove')}</Button>
        <Button disabled={busy} onClick={() => setConfirm(false)}>{t('llm.cancel')}</Button>
      </Cluster>
      {error && <p role="alert">{error}</p>}
    </>
  );
  return (
    <FormGrid aria-label={t('llm.title')} onSubmit={(event) => {
      event.preventDefault();
      submit(new FormData(event.currentTarget));
    }} below={<>
      <Field multiline rows={2} label={t('llm.models')} required value={text} onChange={(e) => setText(e.target.value)} placeholder="deepseek-chat" />
      <ModelPrices models={models} prices={prices} builtin={protocol === 'anthropic'}
        onChange={(model, draft) => setPrices((old) => ({ ...old, [model]: draft }))} open={models.some((m) => filled(prices[m]))} />
      <p className={styles.hint}>{t('llm.hint')}</p>
      {error && <p role="alert">{error}</p>}
    </>} actions={<Cluster>
      <Button type="submit" variant="fill" loading={busy}>{t('llm.save')}</Button>
      <Button disabled={busy} onClick={close}>{t('llm.cancel')}</Button>
      {current && <Button variant="linkDanger" disabled={busy} onClick={() => setConfirm(true)}>{t('llm.remove')}</Button>}
    </Cluster>}>
      <Field label={t('llm.name')} required maxLength={64} value={native ? protocol : name} readOnly={native}
        onChange={(e) => setName(e.target.value)} placeholder="deepseek-fast" />
      <Select label={t('llm.protocol')} value={protocol} onValueChange={setProtocol}
        options={PROTOCOLS.filter((v) => !current || (isNative(current.id) ? v === current.protocol : !isNative(v)))
          .map((value) => ({ value, label: t(`llm.formats.${value}`) }))} />
      <Field type="url" label={t('llm.url')} required value={endpoint} onChange={(e) => setEndpoint(e.target.value)}
        placeholder={protocol === 'openai' ? 'https://api.example.com/v1' : 'https://api.example.com'} />
      <Field type="password" name="secret" label={t('llm.secret')} required={needKey} autoComplete="new-password"
        placeholder={needKey ? '' : t(current?.key_tail ? 'llm.keepTail' : 'llm.keep', { tail: current?.key_tail })} />
    </FormGrid>
  );
}
