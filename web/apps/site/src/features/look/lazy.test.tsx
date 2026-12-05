import { render, waitFor } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Festive, Garland, LogoDeco } from './lazy';

describe('ленивый праздничный декор', () => {
  it('гирлянда и корона появляются после загрузки куска, а не сразу', async () => {
    const { container } = render(
      <Festive>
        <Garland />
        <LogoDeco pro fest={false} />
      </Festive>,
    );
    expect(container.querySelector('svg')).toBeNull();
    await waitFor(() => expect(container.querySelectorAll('svg').length).toBeGreaterThanOrEqual(2));
  });
});
