// A test that passes, and that a mutant of `add` passes too: `a - b` is 0
// for 0 and 0 as well.
import { expect, test } from 'vitest';

import { add } from '../src/add.ts';

test('nothing and nothing are nothing', () => {
    expect(add(0, 0)).toBe(0);
});
