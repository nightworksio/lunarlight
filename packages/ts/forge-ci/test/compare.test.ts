import { expect, test } from 'vitest';

import { Compared } from '../src/index.ts';

test('a head is ahead, behind, diverged or identical by both of its counts', () => {
    const status = (ahead: number, behind: number | undefined) =>
        new Compared(ahead, behind).status();
    expect([status(2, 0), status(0, 3), status(2, 3), status(0, 0), status(2, undefined)]).toEqual([
        'ahead',
        'behind',
        'diverged',
        'identical',
        undefined,
    ]);
});
