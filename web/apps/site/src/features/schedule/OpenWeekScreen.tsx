import { useTranslation } from '@anime-hub/i18n';
import { Button, EmptyState, Section, SkeletonList } from '@anime-hub/ui';
import { Link } from 'react-router';
import { CatalogHead } from '../catalog/CatalogHead';
import { catalogPath } from '../catalog/paths';
import { LOGIN_PAGE, useViewer } from '../session';
import { useDocumentTitle } from '../title/useDocumentTitle';
import { useOpenWeek } from './hooks';
import { isOut, todayIn } from './model';
import { Slot } from './Slot';
import styles from './ScheduleScreen.module.css';

/** Расписание недели по всему каталогу, открытое без входа: все дни подряд, чтобы страницу читали и люди, и поисковики. Заголовок и вступление пишет API. */
export function OpenWeekScreen() {
  const { t, i18n } = useTranslation('site');
  const week = useOpenWeek();
  const viewer = useViewer();
  useDocumentTitle(week.data?.title, week.data?.title ?? '', t('title'));
  if (week.isError) return <EmptyState title={t('schedule.error')} />;
  if (!week.data) return <SkeletonList rows={6} thumb="cover" trailing aria-label={t('schedule.loading')} />;
  const { title, intro, schedule } = week.data;
  const today = todayIn(schedule.timezone);
  const heading = new Intl.DateTimeFormat(i18n.language, { weekday: 'long', day: 'numeric', month: 'long', timeZone: 'UTC' });
  return (
    <div className={styles.week}>
      <CatalogHead crumb={<Link to={catalogPath('anime')}>{t('catalog.root.anime')}</Link>} title={title} intro={intro}>
        {viewer === 'user'
          ? <Button asChild><Link to="/schedule">{t('schedule.open.mine')}</Link></Button>
          : <Button variant="fill" onClick={() => window.location.assign(LOGIN_PAGE)}>{t('schedule.open.login')}</Button>}
      </CatalogHead>
      {schedule.approximate && <p role="note" className={styles.note}>{t('schedule.approximate')}</p>}
      {schedule.days.map((day) => (
        <Section key={day.date} title={<span className={styles.dayName}>{heading.format(new Date(day.date))}</span>} aside={day.date === today ? t('schedule.today') : t('schedule.count', { count: day.items.length })}>
          {day.items.length === 0 ? <p className={styles.none}>{t('schedule.empty.title')}</p> : (
            <ul className={styles.list}>
              {day.items.map((item) => <Slot key={`${item.kind}:${item.title.id}:${item.episode}`} open item={item} timeZone={schedule.timezone} out={isOut(item, day.date, today)} />)}
            </ul>
          )}
        </Section>
      ))}
    </div>
  );
}
