import { useFormat, useTranslation } from '@anime-hub/i18n';
import { Badge, Button, Chip, DataTable, EmptyState, Panel, SearchField, SkeletonRows, useDebounce } from '@anime-hub/ui';
import { useState } from 'react';
import { ChipRow } from '../../shared/ChipRow';
import { USER_FILTERS, type UserFilter, useUserList } from './useUserList';

const STATUS_TONE = { active: 'ok', blocked: 'bad', deleted: 'off' } as const;

/** Список пользователей: поиск по Telegram id, имени и @нику, чипы фильтров со счётчиками, «Показать ещё». Выбор строки отдаёт наружу ключ человека (Telegram id, а без Telegram — минус номер аккаунта). */
export function UserList({ initial = '', selected, onSelect }: { /** С какого запроса начать. */ initial?: string; selected: number | null; onSelect: (telegramId: number) => void }) {
  const { t } = useTranslation('admin');
  const { date, number } = useFormat();
  const [text, setText] = useState(initial);
  const [filter, setFilter] = useState<UserFilter>('all');
  const q = useDebounce(text.trim(), 300);
  const list = useUserList(q, filter);
  const items = list.data?.pages.flatMap((p) => p.items) ?? [];
  const counts = list.data?.pages[0]?.counts;

  return (
    <Panel aria-label={t('users.list.title')} flow>
      <SearchField compact value={text} onValueChange={setText} label={t('users.search.label')} clearLabel={t('users.search.clear')} placeholder={t('users.search.placeholder')} />
      <ChipRow label={t('users.filter.label')}>
        {USER_FILTERS.map((f) => (
          <Chip key={f} pressed={filter === f} onPressedChange={() => setFilter(f)} count={counts ? number(counts[f]) : undefined}>{t(`users.filter.${f}`)}</Chip>
        ))}
      </ChipRow>
      {list.isPending && <SkeletonRows rows={5} aria-label={t('common.loading')} />}
      {list.isError && <p role="alert">{t('users.list.error')}</p>}
      {list.data && items.length === 0 && <EmptyState title={t('users.list.empty')}>{t('users.list.emptyHint')}</EmptyState>}
      {items.length > 0 && (
        <DataTable
          aria-label={t('users.list.title')}
          minWidth={480}
          columns={[
            { key: 'user', label: t('users.list.user') },
            { key: 'plan', label: t('users.list.plan') },
            { key: 'seen', label: t('users.list.seen') },
            { key: 'status', label: t('users.list.status') },
          ]}
          rows={items.map((u) => ({
            key: String(u.user_id),
            dim: u.status !== 'active',
            open: true,
            cells: [
              <Button key="b" variant="row" aria-current={selected === u.key ? 'true' : undefined} onClick={() => onSelect(u.key)}>
                {u.username ? `@${u.username}` : (u.display_name ?? u.key)}
              </Button>,
              <Badge key="p" tone={u.plan_code === 'free' ? 'neutral' : 'pro'}>{u.plan_name}</Badge>,
              u.last_active_at ? date(u.last_active_at) : '—',
              <Badge key="s" tone={STATUS_TONE[u.status as keyof typeof STATUS_TONE] ?? 'neutral'}>{t(`users.status.${u.status}`, { defaultValue: u.status })}</Badge>,
            ],
          }))}
        />
      )}
      {list.hasNextPage && <Button loading={list.isFetchingNextPage} onClick={() => void list.fetchNextPage()}>{t('users.list.more')}</Button>}
    </Panel>
  );
}
