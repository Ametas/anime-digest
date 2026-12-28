import { useTranslation } from '@anime-hub/i18n';

interface Tag {
  key: string;
  /** Название из словаря API: по-русски. */
  ru: string;
  /** У тега-уровня корзина: «Фансервис: высокий». */
  bucket?: string | null;
}

/** Название тега каталога на языке сайта: перевод по ключу (`tagNames`), иначе русское из API. */
export function useTagLabel() {
  const { t } = useTranslation('site');
  return ({ key, ru, bucket }: Tag): string => {
    const name = t(`tagNames.${key}`, { defaultValue: ru });
    return bucket ? t(`recommendations.tags.${bucket}`, { tag: name }) : name;
  };
}
