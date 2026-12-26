import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    CacheControl,
    CacheControlError,
    type CacheDirective,
    MOST_CACHE_SECONDS,
} from '../src/index.ts';

const crate = tables('http')['CACHING'] as {
    readonly CONTRADICTIONS: readonly (readonly [string, string])[];
    readonly DIRECTIVES: readonly string[];
    readonly KINDS: readonly string[];
};

const TIMED = new Set(['max-age', 's-maxage', 'stale-while-revalidate', 'stale-if-error']);

/** The directive `name`, of a minute where it names a time. */
const named = (name: string): CacheDirective =>
    (TIMED.has(name) ? [name, 60] : name) as CacheDirective;

/** The kind the directives `names` are refused by, or nothing where they are not. */
function refused(...names: readonly string[]): string | undefined {
    try {
        CacheControl.of(names.map(named));
        return undefined;
    } catch (error) {
        return error instanceof CacheControlError ? `${error.kind}: ${error.message}` : 'thrown';
    }
}

test('each directive of the crate is written, read and held by its name', () => {
    for (const name of crate.DIRECTIVES) {
        const kept = CacheControl.of([named(name)]);
        const text = TIMED.has(name) ? `${name}=60` : name;
        expect(String(kept)).toBe(text);
        expect(CacheControl.read(text)?.directives()).toEqual([named(name)]);
        expect(kept.holds(name)).toBe(true);
        expect(kept.holds('x')).toBe(false);
    }
});

test('exactly the pairs the crate lists contradict, in either order', () => {
    const listed = new Set(crate.CONTRADICTIONS.map((pair) => pair.join(' ')));
    for (const one of crate.DIRECTIVES) {
        for (const other of crate.DIRECTIVES) {
            const [forth, back] = [`${one} ${other}`, `${other} ${one}`];
            const pair = listed.has(forth) ? [one, other] : [other, one];
            const said =
                listed.has(forth) || listed.has(back)
                    ? `contradiction: a Cache-Control's \`${pair[0]}\` contradicts its \`${pair[1]}\``
                    : undefined;
            const twice = `repeated: a Cache-Control says \`${one}\` twice`;
            expect(refused(one, other), forth).toBe(one === other ? twice : said);
        }
    }
    expect(refused()).toBe('empty: a Cache-Control holds a directive');
    expect(crate.KINDS).toEqual(['empty', 'repeated', 'contradiction']);
    expect(new CacheControlError('empty', '').name).toBe('CacheControlError');
});

test('a no-store beside a must-understand contradicts nothing, and all else still does', () => {
    expect(refused('must-understand', 'no-store', 'max-age')).toBeUndefined();
    expect(refused('must-understand', 'no-store', 'public')).toBeUndefined();
    expect(refused('must-understand', 'public', 'private')).toMatch(/^contradiction/);
});

test('a time is a whole number of seconds, and 2^31 at most', () => {
    const written = (seconds: number) => String(CacheControl.of([['max-age', seconds]]));
    expect(written(0)).toBe('max-age=0');
    expect(written(MOST_CACHE_SECONDS - 1)).toBe('max-age=2147483647');
    expect(written(MOST_CACHE_SECONDS + 1)).toBe('max-age=2147483648');
    expect(String(CacheControl.read('max-age=99999999999999999999999'))).toBe('max-age=2147483648');
    for (const seconds of [-1, 0.5, Number.NaN]) {
        expect(() => written(seconds)).toThrow(
            new RangeError('the time of a directive is a whole number of seconds'),
        );
    }
});

test('a value is read in any case with space around each directive, and else not at all', () => {
    const read = CacheControl.read(' Max-Age=060 ,PUBLIC\t,immutable ');
    expect(String(read)).toBe('max-age=60, public, immutable');
    for (const none of [
        '',
        'public,',
        'publicly',
        'x public',
        'public x',
        'max-age',
        'max-age=',
        'max-age=-1',
        'max-age=6 0',
        'public=1',
        'private="set-cookie"',
        'public, public',
        'public, private',
    ]) {
        expect(CacheControl.read(none), none).toBeUndefined();
    }
});

test('an answer that is one client’s alone says nothing to a shared cache', () => {
    expect(String(CacheControl.unkept())).toBe('private, no-store');
    const unshared = (text: string) => String(CacheControl.read(text)?.unshared());
    expect(unshared('public, max-age=60, s-maxage=600')).toBe('private, max-age=60');
    expect(unshared('max-age=60, proxy-revalidate')).toBe('private, max-age=60');
    expect(unshared('max-age=60, private')).toBe('max-age=60, private');
    expect(unshared('no-store')).toBe('private, no-store');
});
