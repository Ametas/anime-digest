import { useTranslation } from '@anime-hub/i18n';
import { Cover } from '@anime-hub/ui';
import { type Entry, glyphOf } from './model';

/** Обложка записи: постер источника или нарисованная; на ней тип и год. Одна для карточек, строк и «Продолжить». */
export function TitleCover({ title, fill, className }: { title: Entry['title']; fill?: boolean; className?: string }) {
  const { t } = useTranslation('site');
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year].filter(Boolean).join(' · ');
  return <Cover fill={fill} className={className} src={title.poster_url} seed={title.id} glyph={glyphOf(title.name)} meta={meta} title={title.name} />;
}
