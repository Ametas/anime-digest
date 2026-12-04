import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Panel } from '@anime-hub/ui';

const QUESTIONS = ['expires', 'howToPay', 'refund'] as const;

/** Вопросы про тариф: тексты из переводов, оплата — в боте. */
export function Faq() {
  const { t } = useTranslation('site');
  return (
    <Panel title={t('plan.faq.title')}>
      <Accordion type="single" collapsible>
        {QUESTIONS.map((q) => <AccordionItem key={q} value={q} title={t(`plan.faq.${q}.q`)}>{t(`plan.faq.${q}.a`)}</AccordionItem>)}
      </Accordion>
    </Panel>
  );
}
