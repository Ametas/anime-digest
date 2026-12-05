import { useTranslation } from '@anime-hub/i18n';
import { EmptyState } from '@anime-hub/ui';
import { useSearchParams } from 'react-router';
import { UserCard } from './UserCard';
import { UserList } from './UserList';
import styles from './UsersScreen.module.css';

/** Раздел «Пользователи»: слева список с поиском и фильтрами, справа карточка выбранного. Выбор хранится в адресе (`?u=`): ссылку можно отправить и обновить. */
export function UsersScreen() {
  const { t } = useTranslation('admin');
  const [params, setParams] = useSearchParams();
  const raw = params.get('u');
  const selected = raw && /^\d{1,15}$/.test(raw) ? Number(raw) : null;
  return (
    <div className={styles.grid}>
      <UserList selected={selected} onSelect={(id) => setParams({ u: String(id) }, { replace: true })} />
      <div className={styles.card}>
        {selected === null ? <EmptyState title={t('users.pick.title')}>{t('users.pick.hint')}</EmptyState> : <UserCard key={selected} telegramId={selected} />}
      </div>
    </div>
  );
}
