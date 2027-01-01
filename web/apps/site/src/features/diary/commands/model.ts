import type { components } from '@anime-hub/api/site';

type Schemas = components['schemas'];
export type CommandRow = Schemas['CommandRow'];
export type CommandQuestion = Schemas['CommandQuestion'];
export type CommandPreview = Schemas['CommandPreview'];
export type CommandDraft = Schemas['CommandDraft'];
export type CommandEdit = Schemas['CommandEdit'];
export type CommandValues = Schemas['CommandValues'];
export type CommandOption = Schemas['CommandOption'];

type DraftRow = Schemas['DraftRow'];
type DraftQuestion = Schemas['DraftQuestion'];

/** Строка ответа → строка следующего запроса: только намерение, цель и версия записи, которую видел человек. */
export const toDraftRow = (row: CommandRow): DraftRow => ({
  id: row.id, title_id: row.title_id, source: row.source, external_id: row.external_id,
  intent: row.intent, before: row.before, updated_at: row.updated_at, included: row.included,
});

export const toDraftQuestion = (q: CommandQuestion): DraftQuestion => ({
  id: q.id, code: q.code, query: q.query, intent: q.intent, value: q.value,
  options: q.options.map((o) => ({ title_id: o.title_id })), rows: q.rows, more: q.more,
});

/** Есть ли что сохранять: новая запись или хотя бы одно изменённое поле. */
export const changes = (row: CommandRow) => row.action !== 'patch' || row.changed.length > 0;

/** Уйдёт ли строка по кнопке «Записать». */
export const savable = (row: CommandRow) => row.included && row.issue == null && row.patch != null && changes(row);

export const sameValues = (a: CommandValues | null | undefined, b: CommandValues | null | undefined) =>
  a != null && b != null && a.progress === b.progress && a.status === b.status && (a.rating ?? null) === (b.rating ?? null);
