import { useTranslation } from '@anime-hub/i18n';
import { Button, SearchField, Sheet } from '@anime-hub/ui';
import { type FormEvent, useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import { rubricOptions } from '../features/editorial';
import { SECTIONS } from '../shared/sections';
import styles from './Finder.module.css';

/** `Ctrl K` (на Mac `⌘ K`) открывает поиск с любого экрана. */
export function useFindKey(open: () => void) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== 'KeyK' || !(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
      e.preventDefault();
      open();
    };
    document.addEventListener('keydown', onKey);
    return () => document.removeEventListener('keydown', onKey);
  }, [open]);
}

/** Поиск по админке: экраны, рубрики и человек по нику или ID. Enter открывает первое найденное. */
export function Finder({ open, onOpenChange }: { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation('admin');
  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={t('find.title')} closeLabel={t('find.close')} size="narrow">
      <Found onDone={() => onOpenChange(false)} />
    </Sheet>
  );
}

function Found({ onDone }: { onDone: () => void }) {
  const { t } = useTranslation('admin');
  const navigate = useNavigate();
  const [text, setText] = useState('');
  const q = text.trim().toLowerCase();
  const places = [
    ...SECTIONS.flatMap((s) => s.pages.map((p) => ({ to: p.path as string, name: t(`nav.pages.${p.key}`), where: s.pages.length > 1 ? t(`nav.sections.${s.key}`) : '', words: t(`find.words.${p.key}`) }))),
    ...rubricOptions(t).map((r) => ({ to: `/channel/rubrics?ch=${r.channel}&r=${r.value}`, name: r.label, where: t('find.rubric', { channel: t(`editorial.channel.${r.channel}`) }), words: '' })),
  ];
  const found = q === '' ? places.slice(0, SECTIONS.flatMap((s) => [...s.pages]).length) : [
    ...places.filter((p) => `${p.name} ${p.where} ${p.words}`.toLowerCase().includes(q)),
    { to: `/users?q=${encodeURIComponent(text.trim())}`, name: t('find.person', { q: text.trim() }), where: t('nav.sections.people') },
  ];
  const go = (to: string) => { onDone(); void navigate(to); };
  return (
    <form className={styles.find} role="search" onSubmit={(e: FormEvent) => { e.preventDefault(); if (found[0]) go(found[0].to); }}>
      <SearchField compact focusOnMount value={text} onValueChange={setText} label={t('find.title')} clearLabel={t('find.clear')} placeholder={t('find.placeholder')} />
      <ul className={styles.list} aria-label={t('find.results')}>
        {found.map((p) => (
          <li key={p.to} data-appear className={styles.item}><Button variant="row" onClick={() => go(p.to)}>{p.name}</Button><span>{p.where}</span></li>
        ))}
      </ul>
    </form>
  );
}
