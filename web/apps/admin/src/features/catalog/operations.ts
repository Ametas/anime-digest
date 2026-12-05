import { adminApi } from '../../api';

/** Значения полей формы операции: всё строками, числа разбираем при отправке. */
export type Values = Record<string, string>;

export interface Operation {
  /** Ключ в переводах (`catalog.ops.<key>`) и в списке. */
  key: string;
  fields: readonly { key: string; kind: 'number' | 'text'; optional?: boolean }[];
  /** Необратимое или трудно обратимое: кнопка просит подтверждения вторым кликом. */
  danger?: boolean;
  /** Выполняет вызов API; возвращает ключ и параметры сообщения об итоге (`catalog.ops.<key>.done`). */
  run: (v: Values) => Promise<Record<string, string | number>>;
}

const id = (v: string) => Number(v.trim());

/** Ручные операции каталога: по одной на ручку API. Правила и проверки на сервере; здесь только ввод и вызов. */
export const OPERATIONS: readonly Operation[] = [
  {
    key: 'pin',
    fields: [{ key: 'title_id', kind: 'number' }, { key: 'provider', kind: 'text' }, { key: 'external_id', kind: 'text' }, { key: 'note', kind: 'text', optional: true }],
    run: async (v) => {
      await adminApi.POST('/v1/admin/catalog/pins', { body: { title_id: id(v.title_id!), provider: v.provider!.trim(), external_id: v.external_id!.trim(), note: v.note?.trim() || null } });
      return {};
    },
  },
  {
    key: 'unlink',
    danger: true,
    fields: [{ key: 'provider', kind: 'text' }, { key: 'external_id', kind: 'text' }],
    run: async (v) => {
      await adminApi.POST('/v1/admin/catalog/unlink', { body: { provider: v.provider!.trim(), external_id: v.external_id!.trim() } });
      return {};
    },
  },
  {
    key: 'detach',
    danger: true,
    fields: [{ key: 'title_id', kind: 'number' }],
    run: async (v) => {
      await adminApi.POST('/v1/admin/catalog/franchises/detach', { body: { title_id: id(v.title_id!) } });
      return {};
    },
  },
  {
    key: 'allow',
    fields: [{ key: 'title_id', kind: 'number' }],
    run: async (v) => {
      await adminApi.DELETE('/v1/admin/catalog/franchises/blocks/{title_id}', { params: { path: { title_id: id(v.title_id!) } } });
      return {};
    },
  },
  {
    key: 'dissolve',
    danger: true,
    fields: [{ key: 'franchise_id', kind: 'number' }],
    run: async (v) => {
      const r = (await adminApi.POST('/v1/admin/catalog/franchises/{id}/dissolve', { params: { path: { id: id(v.franchise_id!) } } })).data!;
      return { titles: r.titles, rebuilt: r.rebuilt };
    },
  },
  {
    key: 'purge',
    danger: true,
    // повтор кода — требование API (`confirm` должен совпасть с кодом из пути): защита от случайного удаления
    fields: [{ key: 'code', kind: 'text' }, { key: 'confirm', kind: 'text' }],
    run: async (v) => {
      const code = v.code!.trim();
      const r = (await adminApi.POST('/v1/admin/catalog/providers/{code}/purge', { params: { path: { code } }, body: { confirm: v.confirm!.trim() } })).data!;
      return { rebuilt: r.rebuilt_titles };
    },
  },
];

/** Все обязательные поля заполнены, числовые — целые положительные. */
export function isFilled(op: Operation, v: Values): boolean {
  return op.fields.every((f) => {
    const text = (v[f.key] ?? '').trim();
    if (f.optional && text === '') return true;
    return f.kind === 'number' ? /^\d{1,18}$/.test(text) && Number(text) > 0 : text !== '';
  });
}
