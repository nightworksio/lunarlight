import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Conditions,
    EntityTag,
    type Headers,
    Revision,
    type Weighed,
    notModifiedKeeps,
} from '../src/index.ts';

const crate = tables('http')['CONDITIONAL'] as {
    readonly FIELDS: readonly string[];
    readonly OF_A_BODY: readonly string[];
    readonly WEIGHED: readonly Weighed[];
};

/** The second the version of these tests was last changed at, its date, and those beside it. */
const SECOND = 784_111_777;
const AT = 'Sun, 06 Nov 1994 08:49:37 GMT';
const BEFORE = 'Sun, 06 Nov 1994 08:49:36 GMT';
const AFTER = 'Sun, 06 Nov 1994 08:49:38 GMT';

/** The version tagged `tag` and last changed at `seconds`, each where it is given. */
function revision(tag?: string, seconds?: number): Revision {
    const own = tag === undefined ? undefined : EntityTag.read(tag);
    const held = own === undefined ? Revision.untold() : Revision.untold().tagged(own);
    return seconds === undefined ? held : (held.modified(seconds) ?? held);
}

const first = revision('"v1"', SECOND);

const weighed = (method: string, headers: Headers, held?: Revision) =>
    Conditions.read(method, headers).weigh(held);

/** What a `GET`, a `HEAD` and a `PUT` with `headers` make of `held`. */
const each = (headers: Headers, held?: Revision) =>
    ['GET', 'HEAD', 'PUT'].map((method) => weighed(method, headers, held));

const HOLDS = ['holds', 'holds', 'holds'];
const FAILED = ['failed', 'failed', 'failed'];
const SAME = ['not_modified', 'not_modified', 'failed'];
const UNREAD = ['holds', 'holds', 'failed'];

test('a tag is read as it is written, whole, in printable ASCII', () => {
    for (const written of ['"v1"', 'W/"v1"', '""', '"!#~"']) {
        const tag = EntityTag.read(written);
        expect(String(tag)).toBe(written);
        expect(tag?.weak).toBe(written.startsWith('W'));
    }
    for (const none of [
        '',
        'v1',
        '"v1',
        'w/"v1"',
        ' "v1"',
        '"v1" ',
        'x"v1"',
        '"a b"',
        '"a\u007F"',
        '"é"',
        '"a", "b"',
        '"a"\n',
    ]) {
        expect(EntityTag.read(none), none).toBeUndefined();
    }
});

test('the tag of a body is strong and its digest', () => {
    const tag = EntityTag.ofSha256(new Uint8Array(32).fill(0xfb));
    expect(String(tag)).toBe(`"${'-_v7'.repeat(10)}-_s"`);
    expect(tag.weak).toBe(false);
    for (const length of [31, 33]) {
        expect(() => EntityTag.ofSha256(new Uint8Array(length))).toThrow(
            new RangeError('a SHA-256 digest is 32 bytes'),
        );
    }
});

test('two tags are strongly the same where neither is weak, and weakly where they say the same', () => {
    const [strong, weak, other] = ['"v1"', 'W/"v1"', '"v2"'].map(
        (text) => EntityTag.read(text) ?? EntityTag.ofSha256(new Uint8Array(32)),
    ) as [EntityTag, EntityTag, EntityTag];
    expect([strong, weak, other].map((tag) => strong.strongly(tag))).toEqual([true, false, false]);
    expect([strong, weak, other].map((tag) => weak.strongly(tag))).toEqual([false, false, false]);
    expect([strong, weak, other].map((tag) => weak.weakly(tag))).toEqual([true, true, false]);
});

test('a version is written by what is known of it, from 1970 to the last date', () => {
    expect(Revision.untold().write()).toEqual([]);
    expect(first.write()).toEqual([
        ['etag', '"v1"'],
        ['last-modified', AT],
    ]);
    expect(revision(undefined, 0.9).write()).toEqual([
        ['last-modified', 'Thu, 01 Jan 1970 00:00:00 GMT'],
    ]);
    expect(first.tagged(EntityTag.ofSha256(new Uint8Array(32))).write()).toHaveLength(2);
    expect(Revision.untold().modified(253_402_207_200.5)).toBeDefined();
    for (const none of [-0.5, 253_402_207_201, Number.NaN]) {
        expect(Revision.untold().modified(none)).toBeUndefined();
    }
});

test('a request with no condition holds, whatever the server has', () => {
    expect(each([], first)).toEqual(HOLDS);
    expect(each([])).toEqual(HOLDS);
    expect(each([['Range', 'bytes=0-1']], first)).toEqual(HOLDS);
});

test('an If-Match names a version by a strong tag', () => {
    const of = (named: string, held?: Revision) => each([['If-Match', named]], held);
    expect(of('"v2" ,\t"v1"', first)).toEqual(HOLDS);
    expect(of(' * ', first)).toEqual(HOLDS);
    expect(of('*')).toEqual(FAILED);
    expect(of('"v1"')).toEqual(FAILED);
    expect(of('"v2"', first)).toEqual(FAILED);
    expect(of('W/"v1"', first)).toEqual(FAILED);
    expect(of('"v1"', revision('W/"v1"'))).toEqual(FAILED);
    expect(of('"v1"', revision(undefined, SECOND))).toEqual(FAILED);
    const parted = ['"v1",', ',"v1"', '"v1" "v2"', '"v1"x"v1"', 'abcd,"v1"', '*, "v1"'];
    for (const unread of ['v1', ...parted]) {
        expect(of(unread, first), unread).toEqual(UNREAD);
    }
    const lines: Headers = [
        ['if-match', '"v2"'],
        ['IF-MATCH', '"v1"'],
    ];
    expect(each(lines, first)).toEqual(HOLDS);
});

test('an If-None-Match names a version by its tag, weak or not', () => {
    const of = (named: string, held?: Revision) => each([['If-None-Match', named]], held);
    expect(of('W/"v1"', first)).toEqual(SAME);
    expect(of('"v1"', revision('W/"v1"'))).toEqual(SAME);
    expect(of('*', first)).toEqual(SAME);
    expect(of('*')).toEqual(HOLDS);
    expect(of('"v2"', first)).toEqual(HOLDS);
    expect(of('v1', first)).toEqual(UNREAD);
});

test('a time is asked where no tag was, and read or passed over', () => {
    const of = (name: string, ...dates: readonly string[]) =>
        each(
            dates.map((date) => [name, date] as const),
            first,
        );
    expect(of('If-Unmodified-Since', AT)).toEqual(HOLDS);
    expect(of('If-Unmodified-Since', BEFORE)).toEqual(FAILED);
    expect(of('If-Unmodified-Since', BEFORE, BEFORE)).toEqual(HOLDS);
    expect(of('If-Unmodified-Since', 'yesterday')).toEqual(HOLDS);
    const reads = ['not_modified', 'not_modified', 'holds'];
    expect(of('If-Modified-Since', AT)).toEqual(reads);
    expect(of('If-Modified-Since', AFTER)).toEqual(reads);
    expect(of('If-Modified-Since', BEFORE)).toEqual(HOLDS);
    expect(of('If-Modified-Since', AT, AT)).toEqual(HOLDS);
    expect(of('If-Modified-Since', 'yesterday')).toEqual(HOLDS);
    for (const name of ['If-Modified-Since', 'If-Unmodified-Since']) {
        const date = name === 'If-Modified-Since' ? AFTER : BEFORE;
        expect(each([[name, date]], revision('"v1"'))).toEqual(HOLDS);
        expect(each([[name, date]])).toEqual(HOLDS);
    }
    const beside = (name: string, tags: string, time: string, date: string) =>
        weighed(
            'GET',
            [
                [name, tags],
                [time, date],
            ],
            first,
        );
    expect(beside('If-Match', '"v1"', 'If-Unmodified-Since', BEFORE)).toBe('holds');
    expect(beside('If-Match', 'unread', 'If-Unmodified-Since', BEFORE)).toBe('holds');
    expect(beside('If-None-Match', '"v2"', 'If-Modified-Since', AT)).toBe('holds');
    expect(beside('If-None-Match', 'unread', 'If-Modified-Since', AT)).toBe('holds');
    expect(beside('If-None-Match', '"v1"', 'If-Match', '"v2"')).toBe('failed');
});

test('a part is let of the version an If-Range names', () => {
    const of = (held: Revision, ...named: readonly string[]) =>
        Conditions.read(
            'GET',
            named.map((value) => ['If-Range', value] as const),
        ).letsAPartOf(held);
    expect([of(first), of(first, ' "v1"\t')]).toEqual([true, true]);
    expect(of(first, '"v1"', '"v1"')).toBe(false);
    for (const named of ['"v2"', 'W/"v1"', AT, 'yesterday', '*']) {
        expect(of(first, named), named).toBe(false);
    }
    const dated = revision(undefined, SECOND);
    expect([of(dated, AT), of(dated, BEFORE), of(dated, AFTER)]).toEqual([true, false, false]);
    expect(of(revision('W/"v1"'), 'W/"v1"')).toBe(false);
    expect(of(revision(undefined, SECOND), '"v1"')).toBe(false);
    expect(of(Revision.untold(), 'yesterday')).toBe(false);
    expect(of(revision(undefined, 0), 'Wed, 31 Dec 1969 23:59:59 GMT')).toBe(false);
    expect(of(revision(undefined, 0), 'Thu, 01 Jan 1970 00:00:00 GMT')).toBe(true);
});

test('a 304 leaves out what a body is, and a time a tag tells better', () => {
    for (const name of crate.OF_A_BODY) {
        expect(notModifiedKeeps(name.toUpperCase(), false), name).toBe(false);
    }
    for (const name of ['ETag', 'Vary', 'Content-Location', 'Set-Cookie', ...crate.FIELDS]) {
        expect(notModifiedKeeps(name, true), name).toBe(true);
    }
    expect(notModifiedKeeps('Last-Modified', false)).toBe(true);
    expect(notModifiedKeeps('Last-Modified', true)).toBe(false);
    expect(crate.WEIGHED).toEqual(['holds', 'not_modified', 'failed']);
});
