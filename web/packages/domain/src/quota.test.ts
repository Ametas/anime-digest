import { describe, expect, it } from 'vitest';
import { quotaPercent, quotaTone } from './quota';

describe('quota', () => {
  it('процент зажат в 0–100, без лимита — ноль', () => {
    expect(quotaPercent(13, 300)).toBe(4);
    expect(quotaPercent(500, 300)).toBe(100);
    expect(quotaPercent(5, null)).toBe(0);
    expect(quotaPercent(5, 0)).toBe(0);
  });

  it('тон: норма, предупреждение с 90%, красный при исчерпании', () => {
    expect(quotaTone(100, 300)).toBe('normal');
    expect(quotaTone(270, 300)).toBe('warn');
    expect(quotaTone(299, 300)).toBe('warn');
    expect(quotaTone(300, 300)).toBe('bad');
    expect(quotaTone(10, null)).toBe('normal');
  });
});
