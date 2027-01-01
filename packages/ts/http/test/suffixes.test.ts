import { posix } from 'node:path';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { expect, test } from 'vitest';

import { Jar, JarError, SetCookie } from '../src/index.ts';
import { PUBLIC_SUFFIX_LIST, publicSuffixList } from '../src/psl.ts';
import { Suffixes, asAscii, under } from '../src/suffixes.ts';
import { source } from '../../tools/files.ts';

function read(...rules: string[]): Suffixes {
    const suffixes = new Suffixes();
    for (const rule of rules) {
        suffixes.add(rule);
    }
    return suffixes;
}

function refused(jar: Jar, url: string, text: string): string | undefined {
    const cookie = SetCookie.parse(text);
    if (cookie === undefined) {
        throw new TypeError(`${text} is no cookie`);
    }
    try {
        jar.set(url, cookie);
        return undefined;
    } catch (error) {
        return (error as JarError).kind;
    }
}

test('a line that opens as a comment holds no rule, with a space after it or none', () => {
    const suffixes = read('//co.uk', '// co.uk', '//', '', '  ', 'co.uk//');
    expect(suffixes.size).toBe(1);
    expect(suffixes.isPublic('co.uk//')).toBe(true);
});

test('a name is public whole and no name under it is', () => {
    const list = read('co.uk', '.CO.JP', 'ac.uk.', '  gov.uk  and words after it');
    expect(
        ['co.uk', 'co.uk.', 'co.jp', 'ac.uk', 'gov.uk', 'example.co.uk'].map((name) =>
            list.isPublic(name),
        ),
    ).toEqual([true, true, true, true, true, false]);
    expect(list.size).toBe(4);
});

test('a name of one label is always public', () => {
    const list = new Suffixes();
    expect(['uk', 'localhost.', '', 'example.uk'].map((name) => list.isPublic(name))).toEqual([
        true,
        true,
        true,
        false,
    ]);
});

test('a wildcard names every name of one label under it and an exception takes one out', () => {
    const list = read('*.ck', '!www.ck');
    expect(
        ['co.ck', 'ck', 'www.ck', 'a.www.ck', 'a.co.ck', 'ck.example'].map((name) =>
            list.isPublic(name),
        ),
    ).toEqual([true, true, false, false, false, false]);
    expect(list.size).toBe(2);
});

test('an exception prevails over a name the list also holds', () => {
    const list = read('*.kawasaki.jp', '!city.kawasaki.jp', 'city.kawasaki.jp');
    expect(
        ['city.kawasaki.jp', 'ward.kawasaki.jp', 'kawasaki.jp'].map((name) => list.isPublic(name)),
    ).toEqual([false, true, false]);
});

test('comments, blank lines and empty rules are no rules', () => {
    const list = read('// co.uk', '  // ac.uk', '', '   ', '!', '*.', '.', '\tnet.uk\r');
    expect(['co.uk', 'ac.uk', 'net.uk'].map((name) => list.isPublic(name))).toEqual([
        false,
        false,
        true,
    ]);
    expect(list.size).toBe(1);
});

test('a name in Unicode is matched by its A-label', () => {
    const list = read('公司.cn', '*.公司.香港', '!b\u00fccher.公司.香港');
    expect(
        [
            'xn--55qx5d.cn',
            'a.xn--55qx5d.xn--j6w193g',
            'xn--bcher-kva.xn--55qx5d.xn--j6w193g',
            '公司.cn',
        ].map((name) => list.isPublic(name)),
    ).toEqual([true, true, false, false]);
    // A label past ASCII that is no U-label, as one in capitals is not, names no host.
    expect(read('B\u00fccher.example', 'a.\u0300x').size).toBe(0);
});

test('the names under a name stop at two labels', () => {
    expect(under('a.b.c')).toEqual(['a.b.c', 'b.c']);
    expect(under('b.c')).toEqual(['b.c']);
    expect(under('c')).toEqual([]);
    expect(asAscii('')).toBeUndefined();
    expect(asAscii('A.b')).toBe('a.b');
});

test('the list carried is the one every implementation reads, and its every rule is read', () => {
    expect(PUBLIC_SUFFIX_LIST).toBe(source('crates/lunarlight-http/data/public-suffix-list.txt'));
    const lines = publicSuffixList();
    expect(lines[0]?.startsWith('//')).toBe(true);
    expect(lines.some((line) => line.startsWith('public-suffix-list '))).toBe(false);
    const rules = lines.filter((line) => line !== '' && !line.startsWith('//'));
    expect(read(...lines).size).toBe(rules.length);
});

test('a jar that takes the list refuses its suffixes', () => {
    const jar = new Jar(new StoppedClock(new Date(0)))
        .scope('host')
        .publicSuffixes(publicSuffixList());
    expect(refused(jar, 'https://evil.co.uk/', 'a=1; Domain=co.uk')).toBe('public_suffix');
    expect(refused(jar, 'https://evil.co.ck/', 'a=1; Domain=co.ck')).toBe('public_suffix');
    expect(refused(jar, 'https://a.www.ck/', 'a=1; Domain=www.ck')).toBeUndefined();
    expect(refused(jar, 'https://a.xn--55qx5d.cn/', 'a=1; Domain=xn--55qx5d.cn')).toBe(
        'public_suffix',
    );
    // Rules handed later are added to the list's.
    jar.publicSuffixes(['example.internal']);
    expect(refused(jar, 'https://a.example.internal/', 'a=1; Domain=example.internal')).toBe(
        'public_suffix',
    );
    expect(refused(jar, 'https://evil.co.uk/', 'b=1; Domain=co.uk')).toBe('public_suffix');
});

/** Each module of the package that loading `from` loads, itself among them. */
function reached(from: string): Set<string> {
    const found = new Set([from]);
    // What is added while the set is gone through is gone through too.
    for (const module of found) {
        const text = source(`packages/ts/http/src/${module}`);
        for (const [, path = ''] of text.matchAll(/\b(?:from|import)\s*\(?\s*'(\.[^']+)'/gu)) {
            found.add(posix.join(posix.dirname(module), path));
        }
    }
    return found;
}

test("the package's own entry reaches no part of the list, which is an entry of its own", () => {
    const own = reached('index.ts');
    expect(own).toContain('jar.ts');
    expect(own).toContain('suffixes.ts');
    expect(own).not.toContain('psl.ts');
    expect(own).not.toContain('suffix-list.ts');
    expect(reached('psl.ts')).toEqual(new Set(['psl.ts', 'suffix-list.ts']));
});
