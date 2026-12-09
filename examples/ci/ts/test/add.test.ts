// The test that kills every mutant of `add`.
import { expect, test } from 'vitest';

import { add } from '../src/add.ts';

test('two and three are five', () => {
    expect(add(2, 3)).toBe(5);
});
