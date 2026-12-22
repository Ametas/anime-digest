import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Field } from '@anime-hub/ui';
import styles from './Models.module.css';
import { EMPTY, type PriceDraft } from './prices';

interface Props {
  models: string[];
  prices: Record<string, PriceDraft>;
  /** У поставщика есть встроенный прайс: цены можно не указывать. */
  builtin: boolean;
  /** Раскрыть сразу: цены уже указаны. */
  open: boolean;
  onChange: (model: string, draft: PriceDraft) => void;
}

/** Цены моделей подключения: без них расходы видны только в токенах. */
export function ModelPrices({ models, prices, builtin, open, onChange }: Props) {
  const { t } = useTranslation('admin');
  if (models.length === 0) return null;
  return (
    <Accordion type="single" collapsible defaultValue={open ? 'prices' : undefined}>
      <AccordionItem value="prices" title={t('llm.prices.title')}>
        <p className={styles.hint}>{t(builtin ? 'llm.prices.builtin' : 'llm.prices.hint')}</p>
        {[...new Set(models)].map((model) => {
          const draft = prices[model] ?? EMPTY;
          const field = (name: keyof PriceDraft) => (
            <Field label={t(`llm.prices.${name}`)} aria-label={t('llm.prices.of', { kind: t(`llm.prices.${name}`), model })} inputMode="decimal"
              value={draft[name]} onChange={(e) => onChange(model, { ...draft, [name]: e.target.value })} />
          );
          return (
            <div key={model} className={styles.price}>
              <span className={styles.model}>{model}</span>
              {field('input')}
              {field('output')}
              {field('cache')}
            </div>
          );
        })}
      </AccordionItem>
    </Accordion>
  );
}
