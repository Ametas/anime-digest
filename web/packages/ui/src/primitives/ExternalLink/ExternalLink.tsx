import type { AnchorHTMLAttributes } from 'react';

export interface ExternalLinkProps extends Omit<AnchorHTMLAttributes<HTMLAnchorElement>, 'href' | 'target' | 'rel'> {
  /** Адрес из внешнего источника: недоверенный, пропускаем только `https:`. */
  href: string;
}

/** Безопасная ссылка наружу. Любой `href` из данных (ссылка просмотра, сайт источника) идёт только через неё. */
export function isSafeExternalUrl(href: string): boolean {
  try {
    return new URL(href).protocol === 'https:';
  } catch {
    return false;
  }
}

export function ExternalLink({ href, children, ...rest }: ExternalLinkProps) {
  if (!isSafeExternalUrl(href)) return <span {...rest}>{children}</span>;
  return <a href={href} target="_blank" rel="noopener noreferrer" {...rest}>{children}</a>;
}
