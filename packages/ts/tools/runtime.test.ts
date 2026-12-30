// The runtime's own Unicode and time zones, which the twins answer by where the crates' tables would
// be large: normalisation, case mapping and the rules of a zone (`vectors/README.md`, "What a
// runtime answers by"). A runtime older than what the crates answer by can answer otherwise of what
// changed since, so each is held to be no older.
import { expect, test } from 'vitest';

import { source, tables } from './files.ts';

/**
 * The release of the IANA time zone database the zones of `vectors/schedule/` and `vectors/ical/`
 * were written from, and the version of the crate `jiff-tzdb` that bundles it, which the Rust tests
 * read: `vectors/schedule/README.md` says the same.
 */
const ZONES = { tzdb: '1.0.0', release: '2026f' } as const;

/** A version of Unicode as its numbers, `17.0` and `17.0.0` alike. */
function unicodeOf(version: string): readonly number[] {
    const numbers = version.split('.').map(Number);
    while (numbers.length < 3) {
        numbers.push(0);
    }
    return numbers;
}

/** Whether `one` is older than `other`, each a version's numbers, the first the most significant. */
function olderNumbers(one: readonly number[], other: readonly number[]): boolean {
    const at = one.findIndex((number, index) => number !== other[index]);
    return at >= 0 && Number(one[at]) < Number(other[at]);
}

/**
 * Whether the release `one` of the time zone database is older than `other`: the year first, then
 * its letters, `z` before `za`.
 */
function olderRelease(one: string, other: string): boolean {
    const year = (release: string): number => Number(release.slice(0, 4));
    const letters = (release: string): string => release.slice(4);
    if (year(one) !== year(other)) {
        return year(one) < year(other);
    }
    const [mine, theirs] = [letters(one), letters(other)];
    return mine.length === theirs.length ? mine < theirs : mine.length < theirs.length;
}

test('a version and a release are compared by their parts, not as text', () => {
    expect(unicodeOf('17.0')).toEqual([17, 0, 0]);
    expect(olderNumbers([9, 0, 0], [17, 0, 0])).toBe(true);
    expect(olderNumbers([17, 0, 0], [17, 0, 0])).toBe(false);
    expect(olderNumbers([17, 1, 0], [17, 0, 1])).toBe(false);
    expect(olderRelease('2026b', '2026f')).toBe(true);
    expect(olderRelease('2026f', '2026f')).toBe(false);
    expect(olderRelease('2027a', '2026f')).toBe(false);
    expect(olderRelease('2025z', '2026a')).toBe(true);
    expect(olderRelease('2026z', '2026za')).toBe(true);
    expect(olderRelease('2026za', '2026z')).toBe(false);
});

test("the runtime's Unicode is no older than the unicode crate's", () => {
    const crate = String(tables('unicode')['UNICODE']);
    const runtime = String(process.versions['unicode']);
    expect(olderNumbers(unicodeOf(runtime), unicodeOf(crate)), `${runtime} < ${crate}`).toBe(false);
});

test('the release the zones were written from is the one jiff-tzdb bundles', () => {
    const locked = /\nname = "jiff-tzdb"\nversion = "([^"]+)"\n/.exec(source('Cargo.lock'));
    expect(locked?.[1]).toBe(ZONES.tzdb);
    expect(source('vectors/schedule/README.md')).toContain(`release ${ZONES.release}`);
});

test("the runtime's time zone database is no older than the one the zones were written from", () => {
    const runtime = String(process.versions['tz']);
    expect(olderRelease(runtime, ZONES.release), `${runtime} < ${ZONES.release}`).toBe(false);
});
