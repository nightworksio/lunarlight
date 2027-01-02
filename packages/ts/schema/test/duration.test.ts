// A duration as RFC 3339 writes one, whose numbers are whole in every part.
import { expect, test } from 'vitest';

import { holds } from '../src/formats.ts';

test('a duration holds no fraction, whichever part has one', () => {
    const held = (text: string): boolean | undefined => holds('duration', text, 2000);
    expect([held('P1DT1H'), held('PT1M5S'), held('P2W')]).toEqual([true, true, true]);
    for (const text of ['PT1.5S', 'P1DT1.5S', 'PT1M0.5S', 'PT1,5H', 'P0.5D']) {
        expect(held(text), text).toBe(false);
    }
});
