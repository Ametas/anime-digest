import { useTranslation } from '@anime-hub/i18n';
import { Cover } from '@anime-hub/ui';
import { type Entry, glyphOf } from './model';

/** Что нужно обложке: запись дневника, карточка каталога и тайтл франшизы дают эти поля. */
type CoverTitle = Pick<Entry['title'], 'id' | 'name' | 'kind' | 'year'> & { poster_url?: string | null };

/** Обложка записи: постер источника или нарисованная; на ней тип и год. Одна для карточек, строк и «Продолжить». `bare` — без названия на нарисованной обложке (оно уже подписано рядом); `compact` — миниатюра: без подписи типа и года, остаётся один знак. */
export function TitleCover({ title, fill, className, bare, compact }: { title: CoverTitle; fill?: boolean; className?: string; bare?: boolean; compact?: boolean }) {
  const { t } = useTranslation('site');
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year].filter(Boolean).join(' · ');
  return <Cover fill={fill} className={className} src={title.poster_url} seed={title.id} glyph={glyphOf(title.name)} meta={compact ? undefined : meta} title={bare ? undefined : title.name} />;
}
