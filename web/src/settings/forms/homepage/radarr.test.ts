import { describe, expect, it } from 'vitest';
import type { SettingField } from '../../model';
import { isField } from '../../values';
import { RADARR } from './radarr';

function field(key: string): SettingField {
  const found = RADARR.page.sections
    .flatMap((section) => section.entries)
    .filter(isField)
    .find((candidate) => candidate.key === key);
  if (!found) throw new Error(`no field ${key}`);
  return found;
}

describe('the Radarr form', () => {
  // The server keeps no copy of the recommendations, so a short time would make every
  // open homepage ask Radarr that often (D-252).
  it('offers the recommendations a refresh time of one minute to one hour', () => {
    const refresh = field('homepageRadarrRecommendationsRefresh');
    expect(refresh.kind).toBe('select');
    const values = refresh.kind === 'select' ? (refresh.choices ?? []).map((c) => c.value) : [];
    expect(values).toEqual(['60000', '300000', '600000', '900000', '1800000', '3600000']);
  });

  it('keeps the short refresh times for the queue', () => {
    const refresh = field('homepageRadarrQueueRefresh');
    const values = refresh.kind === 'select' ? (refresh.choices ?? []).map((c) => c.value) : [];
    expect(values[0]).toBe('2500');
  });
});
