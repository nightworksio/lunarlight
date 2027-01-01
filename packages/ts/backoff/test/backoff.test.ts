import { expect, test } from 'vitest';

import { Backoff, Jitter, MOST_FAILURES, MOST_WAIT, share } from '../src/index.ts';

const most = MOST_WAIT;

test('the standard waits a second to a minute, jittered', () => {
    expect([Backoff.STANDARD.first, Backoff.STANDARD.longest, Backoff.STANDARD.jitter]).toEqual([
        1000,
        60_000,
        true,
    ]);
    const plain = new Backoff(1000, 60_000);
    expect([plain.wait(0), plain.wait(3), plain.wait(9)]).toEqual([1000, 8000, 60_000]);
    // Made with no jitter named, it is not jittered: a draw does not move its wait.
    expect(plain.jitter).toBe(false);
    expect(plain.wait(1, 0)).toBe(2000);
    expect(Backoff.STANDARD.wait(1, 32_768)).toBe(1500);
    expect(Backoff.STANDARD.wait(2, 32_768)).toBe(3000);
    expect(Backoff.STANDARD.wait(2)).toBe(4000);
});

test('the longest waits are worked out exactly', () => {
    expect(share(most, 0xffff)).toBe(most - Math.floor(most / 65_536) - 1);
    expect(share(most, 0x8000)).toBe(Math.floor(most / 2));
    const longest = new Backoff(most, most, true);
    expect(longest.wait(0)).toBe(most);
    expect(longest.wait(31, 0xffff)).toBe(
        Math.floor(most / 2) + share(Math.floor(most / 2), 0xffff),
    );
    expect(new Backoff(2, most).wait(MOST_FAILURES)).toBe(most);
    expect(new Backoff(1, most).wait(31)).toBe(2 ** 31);
    expect(new Backoff(1, most).wait(32)).toBe(most);
    expect(new Backoff(Math.floor(most / 2), most).wait(1)).toBe(most - 1);
    expect(new Backoff(0, 0, true).wait(5, 1)).toBe(0);
    expect(Jitter.percent(100)?.spread(most, 0xffff)).toBe(most);
    expect(Jitter.percent(100)?.spread(most, 0)).toBe(0);
    expect(Jitter.TENTH.spread(most, 0)).toBe(most - Math.floor(most / 10));
});

test('a jittered wait of a millisecond is never moved to none', () => {
    const shortest = new Backoff(1, 1000, true);
    expect([shortest.wait(0, 0), shortest.wait(0, 0xffff), shortest.wait(1, 0)]).toEqual([1, 1, 1]);
    expect(new Backoff(0, 1000, true).wait(3, 0xffff)).toBe(0);
});

test('a jitter is a whole share from none to all', () => {
    expect(Jitter.TENTH.get()).toBe(10);
    expect(Jitter.percent(0)?.get()).toBe(0);
    for (const refused of [-1, 101, 1.5]) {
        expect(Jitter.percent(refused)).toBeUndefined();
    }
    expect(Jitter.percent(0)?.spread(1000, 0xffff)).toBe(1000);
});

test("what Rust's types hold is refused", () => {
    const refused: [() => unknown, string][] = [
        [() => new Backoff(-1, 1), 'the first wait is a count of milliseconds'],
        [() => new Backoff(1, most + 1), 'the longest wait is a count'],
        [() => new Backoff(0.5, 1), 'not 0.5'],
        [() => Backoff.STANDARD.wait(-1), 'the failures in a row are a count'],
        [() => Backoff.STANDARD.wait(MOST_FAILURES + 1), 'not 4294967296'],
        [() => Backoff.STANDARD.wait(0.5), 'not 0.5'],
        [() => Backoff.STANDARD.wait(0, 0x1_0000), 'a draw is a number from 0 to 65535'],
        [() => Backoff.STANDARD.wait(0, 0.5), 'not 0.5'],
        [() => new Backoff(1, 2).wait(0, 0x1_0000), 'a draw is a number from 0 to 65535'],
        [() => share(1, -1), 'not -1'],
        [() => share(-1, 0), 'the whole is a count'],
        [() => Jitter.TENTH.spread(-1, 0), 'the wait is a count'],
        [() => Jitter.TENTH.spread(most + 1, 0), 'not 9007199254740992'],
        [() => Jitter.TENTH.spread(1000, 0x1_0000), 'a draw is a number from 0 to 65535'],
    ];
    for (const [call, said] of refused) {
        expect(call).toThrow(RangeError);
        expect(call).toThrow(said);
    }
});
