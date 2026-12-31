import { useTranslation } from '@anime-hub/i18n';
import { Button, DiaryIcon, DownIcon, FriendsIcon, HomeIcon, Reveal, SearchIcon, SendIcon, SettingsIcon, SparkIcon, useSlider } from '@anime-hub/ui';
import { type ReactNode, useEffect, useRef, useState } from 'react';
import { Link, useSearchParams } from 'react-router';
import { LogoutButton } from '../features/session';
import { isEmbedded } from '../embedded';
import { type Counts, type Page, type placeOf, type Section, SECTIONS, totalOf } from '../shared/sections';
import styles from './Menu.module.css';

type Place = ReturnType<typeof placeOf>;
interface MenuProps { place: Place; counts: Counts; onFind: () => void }

const ICONS: Record<Section['key'], ReactNode> = {
  today: <HomeIcon />, channel: <SendIcon />, people: <FriendsIcon />, catalog: <DiaryIcon />, models: <SparkIcon />, settings: <SettingsIcon />,
};

/** Сколько ждёт решения. Изменилось — число подпрыгивает (новый `key`). */
function Count({ n, strong }: { n: number; strong?: boolean }) {
  const { t } = useTranslation('admin');
  if (n === 0) return null;
  return <span key={n} className={strong ? `${styles.count} ${styles.strong}` : styles.count} aria-label={t('nav.waiting', { count: n })}>{n}</span>;
}

function SectionLink({ section, place, counts }: { section: Section; place: Place; counts: Counts }) {
  const { t } = useTranslation('admin');
  const here = section === place.section;
  // у раздела с подразделами отмечен подраздел, а не он сам
  return (
    <Link to={section.pages[0].path} className={styles.section} data-here={here || undefined} aria-current={here && section.pages.length === 1 ? 'page' : undefined}>
      <span className={styles.icon} aria-hidden="true">{ICONS[section.key]}</span>
      {t(`nav.sections.${section.key}`)}
      {!(here && section.pages.length > 1) && <Count strong n={totalOf(section, counts)} />}
    </Link>
  );
}

/** Подраздел. Внутри «Канала» выбранный канал (`?ch=manga`) не теряется при переходе. */
function PageLink({ page, place, count }: { page: Page; place: Place; count: number }) {
  const { t } = useTranslation('admin');
  const [params] = useSearchParams();
  const keep = place.section.key === 'channel' && page.path.startsWith('/channel') && params.get('ch') === 'manga' ? '?ch=manga' : '';
  return (
    <Link to={page.path + keep} className={styles.page} aria-current={page === place.page ? 'page' : undefined}>
      {t(`nav.pages.${page.key}`)}<Count n={count} />
    </Link>
  );
}

function Foot() {
  const { t } = useTranslation('admin');
  return (
    <div className={styles.foot}>
      {!isEmbedded() && <Button size="sm" onClick={() => window.location.assign('/')}>{t('session.toSite')}</Button>}
      <LogoutButton />
    </div>
  );
}

/** Меню сбоку: шесть разделов, у открытого раскрыты подразделы. Отметка перетекает к выбранному экрану. */
export function SideMenu({ place, counts, onFind }: MenuProps) {
  const { t } = useTranslation('admin');
  const nav = useRef<HTMLElement>(null);
  useSlider(nav, "[aria-current='page']", place.page.key);
  return (
    <aside className={styles.side}>
      <Button size="sm" className={styles.find} aria-keyshortcuts="Control+K Meta+K" onClick={onFind}><SearchIcon /><span>{t('find.button')}</span><kbd>{t('find.keys')}</kbd></Button>
      <nav ref={nav} className={styles.nav} aria-label={t('nav.label')}>
        <span className={styles.mark} aria-hidden="true" />
        {SECTIONS.map((section) => (
          <div key={section.key}>
            <SectionLink section={section} place={place} counts={counts} />
            {section.pages.length > 1 && (
              <Reveal open={section === place.section} still={section === place.section}>
                <div className={styles.pages}>
                  {section.pages.map((page) => <PageLink key={page.key} page={page} place={place} count={counts[page.key] ?? 0} />)}
                </div>
              </Reveal>
            )}
          </div>
        ))}
      </nav>
      <Foot />
    </aside>
  );
}

/** Меню узкого экрана: кнопка раздела раскрывает остальные, подразделы — рядом вкладок. */
export function TopMenu({ place, counts, onFind }: MenuProps) {
  const { t } = useTranslation('admin');
  const [open, setOpen] = useState(false);
  const [path, setPath] = useState(place.page.path);
  // перешли на другой экран: список разделов закрывается
  if (path !== place.page.path) { setPath(place.page.path); setOpen(false); }
  const tabs = useRef<HTMLElement>(null);
  useSlider(tabs, "[aria-current='page']", place.page.key);
  // вкладок больше, чем помещается: выбранная всегда видна, и когда рядом с соседними появились числа
  const here = totalOf(place.section, counts);
  useEffect(() => {
    const row = tabs.current;
    const on = row?.querySelector<HTMLElement>("[aria-current='page']");
    if (row && on && row.scrollWidth > row.clientWidth) row.scrollTo({ left: on.offsetLeft - 16, behavior: 'smooth' });
  }, [place.page.key, here]);
  const waiting = SECTIONS.filter((s) => s !== place.section).reduce((sum, s) => sum + totalOf(s, counts), 0);
  return (
    <div className={styles.top}>
      <div className={styles.bar}>
        <Button aria-expanded={open} className={styles.where} onClick={() => setOpen(!open)}>
          <span className={styles.icon} aria-hidden="true">{ICONS[place.section.key]}</span>
          {t(`nav.sections.${place.section.key}`)}
          <span className={styles.chevron} data-open={open || undefined} aria-hidden="true"><DownIcon /></span>
          {!open && <Count strong n={waiting} />}
        </Button>
        <Button size="icon" variant="ghost" aria-label={t('find.button')} onClick={onFind}><SearchIcon /></Button>
      </div>
      <Reveal open={open}>
        <nav className={styles.sheet} aria-label={t('nav.label')}>
          {SECTIONS.map((section) => <SectionLink key={section.key} section={section} place={place} counts={counts} />)}
          <Foot />
        </nav>
      </Reveal>
      {place.section.pages.length > 1 && (
        <nav key={place.section.key} ref={tabs} className={styles.tabs} aria-label={t(`nav.sections.${place.section.key}`)}>
          <span className={styles.mark} aria-hidden="true" />
          {place.section.pages.map((page) => <PageLink key={page.key} page={page} place={place} count={counts[page.key] ?? 0} />)}
        </nav>
      )}
    </div>
  );
}
