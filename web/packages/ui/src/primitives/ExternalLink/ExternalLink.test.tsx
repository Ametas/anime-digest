import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { ExternalLink, isSafeExternalUrl } from './ExternalLink';

describe('ExternalLink', () => {
  it('https открывается в новой вкладке без opener', () => {
    render(<ExternalLink href="https://example.com/watch">Смотреть</ExternalLink>);
    const a = screen.getByRole('link', { name: 'Смотреть' });
    expect(a).toHaveAttribute('target', '_blank');
    expect(a).toHaveAttribute('rel', 'noopener noreferrer');
  });

  it.each(['javascript:alert(1)', 'data:text/html,x', 'http://example.com', '//evil.example', 'не адрес'])('%s не становится ссылкой', (href) => {
    expect(isSafeExternalUrl(href)).toBe(false);
    render(<ExternalLink href={href}>Текст</ExternalLink>);
    expect(screen.queryByRole('link')).toBeNull();
  });
});
