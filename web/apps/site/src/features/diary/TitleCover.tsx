import { useTranslation } from '@anime-hub/i18n';
import { Cover } from '@anime-hub/ui';
import { type Entry, glyphOf } from './model';

/** Обложка записи: постер источника или нарисованная; на ней тип и год. Одна для карточек, строк и «Продолжить». `bare` — без названия на нарисованной обложке (оно уже подписано рядом). */
export function TitleCover({ title, fill, className, bare }: { title: Entry['title']; fill?: boolean; className?: string; bare?: boolean }) {
  const { t } = useTranslation('site');
  const kind = title.kind ? t(`diary.kind.${title.kind}`, { defaultValue: title.kind.toUpperCase() }) : null;
  const meta = [kind, title.year].filter(Boolean).join(' · ');
  return <Cover fill={fill} className={className} src={title.poster_url} seed={title.id} glyph={glyphOf(title.name)} meta={meta} title={bare ? undefined : title.name} />;
}
