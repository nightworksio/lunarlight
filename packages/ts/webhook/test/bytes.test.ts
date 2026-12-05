import { expect, test } from 'vitest';

import { cut } from '../src/bytes.ts';

test('a text is cut at its first separator, wherever that is', () => {
    expect([cut('a=b=c', '='), cut('=a', '='), cut('a', '=')]).toEqual([
        ['a', 'b=c'],
        ['', 'a'],
        undefined,
    ]);
});
