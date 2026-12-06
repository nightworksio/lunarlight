import { expect, test } from 'vitest';

import { s, stillFailing } from '../src/index.ts';

test('only something tried again is called persistent', () => {
    expect(stillFailing(0), 'nobody tried at all').toBeUndefined();
    expect(stillFailing(1), 'nobody tried twice').toBeUndefined();
    expect(stillFailing(2)).toBe('still failing after 2 attempts');
    expect(stillFailing(4_294_967_295)).toBe('still failing after 4294967295 attempts');
});

test('one is singular and everything else is not', () => {
    expect([s(1), s(0), s(2), s(Number.MAX_SAFE_INTEGER)]).toEqual(['', 's', 's', 's']);
});
