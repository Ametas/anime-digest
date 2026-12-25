import { useTranslation } from '@anime-hub/i18n';
import { Accordion, AccordionItem, Button } from '@anime-hub/ui';
import type { Media } from '../media';
import { useDismissed, useRestore } from './hooks';
import styles from './Recommendations.module.css';

/** «Скрытое из подбора»: всё, что вы отметили «Не интересно», с кнопкой «Вернуть». Пока скрытого нет, блока нет. */
export function HiddenBlock({ media }: { media: Media }) {
  const { t } = useTranslation('site');
  const dismissed = useDismissed(media);
  const restore = useRestore();
  const items = dismissed.data?.items ?? [];
  if (items.length === 0) return null;
  return (
    <Accordion type="single" collapsible>
      <AccordionItem value="hidden" title={t('recommendations.hidden.title', { count: items.length })}>
        <ul className={styles.hiddenList}>
          {items.map((i) => (
            <li key={i.title.id} className={styles.hiddenCard}>
              <span>{i.title.name}</span>
              <Button size="sm" variant="ghost" loading={restore.isPending && restore.variables === i.title.id} onClick={() => restore.mutate(i.title.id)}>{t('recommendations.hidden.restore')}</Button>
            </li>
          ))}
        </ul>
      </AccordionItem>
    </Accordion>
  );
}
