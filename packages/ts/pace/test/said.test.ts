// What an answer says of a rate limit, by where it says it, and what a count that is none is called.
import { Backoff } from '@nightworksio/lunarlight-backoff';
import { expect, test } from 'vitest';

import { Failure, Hint, Tries } from '../src/index.ts';
import { heard } from '../src/said.ts';
import { answer } from './scripted.ts';

const BACKOFF = new Backoff(1000, 60_000);

test('a rate limit is in the body only where a hint reads it as one there', () => {
    const wait = Hint.seconds(['retry_in']);
    const limited = Hint.rateLimited(['type'], 'RATE_LIMITED');
    const body = '{"type":"RATE_LIMITED","retry_in":3}';
    const said = { kind: 'limited', wait: 3_000_000_000n };
    expect(heard(answer(200, [], body), [limited, wait], true)).toEqual({ ...said, inBody: true });
    // A 403 is refused by its status: the body names the wait alone.
    expect(heard(answer(403, [], body), [wait], true)).toEqual({ ...said, inBody: false });
    expect(heard(answer(403, [], body), [], true)).toEqual({ kind: 'forbidden' });
});

test('a count of tries that is none is refused by what it counts', () => {
    const bound = 'is a count from 0 to 4294967295, not';
    expect(() => new Tries(-1, BACKOFF, 0)).toThrow(new RangeError(`the most tries ${bound} -1`));
    const tries = new Tries(2, BACKOFF, 0);
    expect(() => tries.decide(1.5, Failure.again('down'))).toThrow(
        new RangeError(`the try ${bound} 1.5`),
    );
});
