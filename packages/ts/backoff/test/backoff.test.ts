import { expect, test } from 'vitest';

import { Backoff, Jitter, MOST_FAILURES, MOST_WAIT, draw, share } from '../src/index.ts';

const most = MOST_WAIT;

/** A source of random bytes that gives `bytes` in turn, and throws once they run out. */
function source(...bytes: number[]) {
    return (into: Uint8Array) => {
        for (let at = 0; at < into.length; at++) {
            const next = bytes.shift();
            if (next === undefined) {
                throw new Error('no more bytes');
            }
            into[at] = next;
        }
    };
}

test('the standard waits a second to a minute, jittered', () => {
    expect([Backoff.STANDARD.first, Backoff.STANDARD.longest, Backoff.STANDARD.jitter]).toEqual([
        1000,
        60_000,
        true,
    ]);
    const plain = new Backoff(1000, 60_000, false);
    expect([plain.wait(0), plain.wait(3), plain.wait(9)]).toEqual([1000, 8000, 60_000]);
    expect(Backoff.STANDARD.wait(1, 32_768)).toBe(1500);
    expect(Backoff.STANDARD.wait(2, 32_768)).toBe(3000);
    expect(Backoff.STANDARD.wait(2)).toBe(4000);
});

test('a draw is two bytes big-endian, or none where the host has none', () => {
    expect(draw(source(0x12, 0x34))).toBe(0x1234);
    expect(draw(source(0x12))).toBeUndefined();
    const drawn = draw();
    expect(drawn).toBeGreaterThanOrEqual(0);
    expect(drawn).toBeLessThanOrEqual(0xffff);
});

test('the longest waits are worked out exactly', () => {
    expect(share(most, 0xffff)).toBe(most - Math.floor(most / 65_536) - 1);
    expect(share(most, 0x8000)).toBe(Math.floor(most / 2));
    const longest = new Backoff(most, most, true);
    expect(longest.wait(0)).toBe(most);
    expect(longest.wait(31, 0xffff)).toBe(
        Math.floor(most / 2) + share(Math.floor(most / 2), 0xffff),
    );
    expect(new Backoff(2, most, false).wait(MOST_FAILURES)).toBe(most);
    expect(new Backoff(1, most, false).wait(31)).toBe(2 ** 31);
    expect(new Backoff(1, most, false).wait(32)).toBe(most);
    expect(new Backoff(Math.floor(most / 2), most, false).wait(1)).toBe(most - 1);
    expect(new Backoff(0, 0, true).wait(5, 1)).toBe(0);
    expect(Jitter.percent(100)?.spread(most, 0xffff)).toBe(most);
    expect(Jitter.percent(100)?.spread(most, 0)).toBe(0);
    expect(Jitter.TENTH.spread(most, 0)).toBe(most - Math.floor(most / 10));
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
        [() => new Backoff(-1, 1, false), 'the first wait is a count of milliseconds'],
        [() => new Backoff(1, most + 1, false), 'the longest wait is a count'],
        [() => new Backoff(0.5, 1, false), 'not 0.5'],
        [() => Backoff.STANDARD.wait(-1), 'the failures in a row are a count'],
        [() => Backoff.STANDARD.wait(MOST_FAILURES + 1), 'not 4294967296'],
        [() => Backoff.STANDARD.wait(0.5), 'not 0.5'],
        [() => Backoff.STANDARD.wait(0, 0x1_0000), 'a draw is a number from 0 to 65535'],
        [() => Backoff.STANDARD.wait(0, 0.5), 'not 0.5'],
        [() => share(1, -1), 'not -1'],
        [() => share(-1, 0), 'the whole is a count'],
        [() => Jitter.TENTH.spread(-1, 0), 'the wait is a count'],
        [() => Jitter.TENTH.spread(most + 1, 0), 'not 9007199254740992'],
    ];
    for (const [call, said] of refused) {
        expect(call).toThrow(RangeError);
        expect(call).toThrow(said);
    }
});
