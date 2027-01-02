// The search of things held in order.
import { expect, test } from 'vitest';

import { search } from '../src/index.ts';

test('a search answers how many come before, asking of halves', () => {
    for (let length = 0; length <= 9; length++) {
        for (let before = 0; before <= length; before++) {
            expect(search(length, (place) => place < before)).toBe(before);
        }
    }
    let asked = 0;
    const counted = (place: number): boolean => {
        asked++;
        return place < 700_000;
    };
    expect(search(1_000_000, counted)).toBe(700_000);
    expect(asked).toBeLessThanOrEqual(20);
});
