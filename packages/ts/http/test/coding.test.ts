import { expect, test } from 'vitest';

import {
    ACCEPT_ENCODING,
    GZIP_CODING,
    IDENTITY_CODING,
    MOST_CODINGS,
    chosenCoding,
    varying,
    weakenedTag,
} from '../src/index.ts';

const BOTH = [GZIP_CODING, IDENTITY_CODING];

test('a coding is chosen by its weight and then by the server', () => {
    const chosen = (field: string) => chosenCoding(field, BOTH);
    expect(chosen('gzip, deflate, br')).toBe('gzip');
    expect(chosen(' GZip \t; Q=0.001 ')).toBe('gzip');
    expect(chosen('gzip;q=0.5, identity;q=0.5')).toBe('gzip');
    expect(chosen('gzip;q=0.5, identity;q=0.501')).toBe('identity');
    expect(chosen('gzip;q=0.1, *;q=0.2')).toBe('identity');
    expect(chosen('*')).toBe('gzip');
    expect(chosen('gzip;q=0, *')).toBe('identity');
    expect(chosen('gzip, gzip;q=0')).toBe('identity');
    expect(chosen('gzip;q=0, gzip')).toBe('identity');
    expect(chosen('x-gzip')).toBe('gzip');
    expect(chosenCoding('gzip, br', ['compress', 'br', 'gzip'])).toBe('br');
    expect(chosenCoding('x-compress', ['br', 'compress'])).toBe('compress');
    expect(chosenCoding('gzip', ['X-GZIP'])).toBe('X-GZIP');
});

test('identity is taken last where nothing names it, and refused by name or with all', () => {
    expect(chosenCoding('br', BOTH)).toBe('identity');
    expect(chosenCoding('', BOTH)).toBe('identity');
    expect(chosenCoding('gzip;q=0.001', ['identity', 'gzip'])).toBe('gzip');
    expect(chosenCoding('identity;q=0', BOTH)).toBeUndefined();
    expect(chosenCoding('*;q=0', BOTH)).toBeUndefined();
    expect(chosenCoding('*;q=0, identity;q=0.1', BOTH)).toBe('identity');
    expect(chosenCoding('br', ['gzip'])).toBeUndefined();
    expect(chosenCoding('gzip', [])).toBeUndefined();
});

test('a request with no field is answered as it is where that is offered', () => {
    expect(chosenCoding(undefined, BOTH)).toBe('identity');
    expect(chosenCoding(undefined, ['br', 'gzip'])).toBe('br');
    expect(chosenCoding(undefined, [])).toBeUndefined();
});

test('an entry that is not written as one is passed over, and so is one past the most', () => {
    for (const entry of [
        'gzip;',
        'gzip;x=1',
        'gzip;q=2',
        'gzip;q=1.001',
        'gzip;q=0.0001',
        'gzip;q=.5',
        'gzip;q=',
        'gzip;q = 1',
        'gzip;q=1;a=b',
        'gzip br',
        '"gzip"',
        'b@d gzip',
    ]) {
        expect(chosenCoding(entry, BOTH), entry).toBe('identity');
        expect(chosenCoding(`${entry}, br`, ['gzip', 'br']), entry).toBe('br');
    }
    // Neither is it a coding by the name it is not written as, nor one that is refused.
    for (const none of ['"gzip"', 'b@d gzip']) {
        expect(chosenCoding(none, [none])).toBeUndefined();
    }
    expect(chosenCoding('gzip;x=1, *', BOTH)).toBe('gzip');
    expect(chosenCoding('gzip;a=b;q=1', BOTH)).toBe('identity');
    expect(chosenCoding('gzip;q=0.', BOTH)).toBe('identity');
    expect(chosenCoding('gzip;q=1.000', BOTH)).toBe('gzip');
    expect(chosenCoding(`${'br,'.repeat(MOST_CODINGS - 1)}gzip`, BOTH)).toBe('gzip');
    expect(chosenCoding(`${'br,'.repeat(MOST_CODINGS)}gzip`, BOTH)).toBe('identity');
});

test('what an answer varies by is named once', () => {
    expect(varying(undefined, ACCEPT_ENCODING)).toBe('Accept-Encoding');
    expect(varying('Origin', '*')).toBe('*');
    expect(varying(' ,\t', ACCEPT_ENCODING)).toBe('Accept-Encoding');
    expect(varying('Origin,Cookie', ACCEPT_ENCODING)).toBe('Origin, Cookie, Accept-Encoding');
    expect(varying('origin, accept-encoding', ACCEPT_ENCODING)).toBe('origin, accept-encoding');
    expect(varying('Origin, *', ACCEPT_ENCODING)).toBe('*');
});

test('a tag of other bytes is weak', () => {
    expect(weakenedTag('"v1"')).toBe('W/"v1"');
    expect(weakenedTag('W/"v1"')).toBe('W/"v1"');
    expect(weakenedTag('""')).toBe('W/""');
    expect(weakenedTag('"!#~"')).toBe('W/"!#~"');
    for (const tag of [
        '',
        '"',
        'v1',
        '"v1',
        'v1"',
        'x"v1"',
        '"v1"x',
        '"a"b"',
        '"a b"',
        '"é"',
        'w/"v1"',
    ]) {
        expect(weakenedTag(tag), tag).toBeUndefined();
    }
});
