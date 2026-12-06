import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import {
    BITMAP,
    LANGUAGES,
    LEGACY,
    RULES,
    TAGS,
    find,
    legacy,
    likely,
    line,
    rule,
    three,
} from '../src/cldr.ts';
import { ALIASES, LIKELY } from '../src/data.ts';
import { Tag, TagError } from '../src/index.ts';
import { canonical, maximized } from '../src/likely.ts';

const refusal = (answer: () => unknown) => {
    try {
        answer();
    } catch (error) {
        return error instanceof TagError ? [error.kind, error.subtag] : error;
    }
    return 'answered';
};

const keysOf = (words: string) => words.split(' ').map((word) => word.split('=')[0] ?? '');

test('the data is the one every implementation reads', () => {
    expect(LIKELY).toBe(source('crates/lunarlight-locale/data/likely.txt'));
    expect(ALIASES).toBe(source('crates/lunarlight-locale/data/aliases.txt'));
    expect(line(LIKELY, 'cldr')).toBe('49');
    expect(line(ALIASES, 'cldr')).toBe('49');
    expect(line(LIKELY, 'nothing')).toBe('');
    expect(line('cl 4\ncldr 49', 'cldr')).toBe('49');
    expect(line('cldr 49', 'cldr')).toBe('49');
});

test.each([TAGS, LEGACY, RULES])('every key is found and nothing between them', (words) => {
    const keys = keysOf(words);
    expect(keys.length).toBeGreaterThan(20);
    expect([...keys].sort()).toEqual(keys);
    for (const word of words.split(' ')) {
        const [key = '', value] = word.split('=');
        expect(find(words, key), key).toBe(value);
        expect(find(words, `${key}0`), key).toBeUndefined();
        expect(find(words, `${key}~`), key).toBeUndefined();
    }
    expect(find(words, '')).toBeUndefined();
    expect(find(words, '~')).toBeUndefined();
});

test('a short table is halved too', () => {
    expect(find('', 'en')).toBeUndefined();
    expect(find('en=en-Latn-US', 'en')).toBe('en-Latn-US');
    expect(find('a=a b=b', 'b')).toBe('b');
    expect(find('a=a b=b', 'c')).toBeUndefined();
});

test('no rule has more than two subtags', () => {
    for (const type of keysOf(RULES)) {
        const subtags = type.split('-').filter((subtag) => subtag !== 'und');
        expect([1, 2], type).toContain(subtags.length);
    }
});

test('a language of three letters is found by its bit', () => {
    expect(three('aaa')).toBe('LatnNG');
    expect(three('aaf')).toBe('MlymIN');
    expect(three('aaq')).toBe('LatnUS');
    expect(three('abq')).toBe('CyrlRU');
    expect(three('zza')).toBe('LatnTR');
    expect(three('zzj')).toBe('HaniCN');
    expect(three('aaj')).toBeUndefined();
    expect(three('zzz')).toBeUndefined();
    // A region of three digits makes a word of its own.
    expect(three('avk')).toBeUndefined();
    for (const not of ['', 'aa', 'aaaa', 'AAA', 'a1a', 'aaa\n']) {
        expect(three(not), not).toBeUndefined();
    }
    let set = 0;
    for (const digit of BITMAP) {
        set += parseInt(digit, 16).toString(2).replaceAll('0', '').length;
    }
    expect(set * 6).toBe(LANGUAGES.length);
});

test('what is likely is found in either table', () => {
    expect(likely('und-Cpmn')).toEqual({ language: 'und', script: 'Cpmn', region: 'CY' });
    expect(likely('und')).toEqual({ language: 'en', script: 'Latn', region: 'US' });
    expect(likely('aaf')).toEqual({ language: 'aaf', script: 'Mlym', region: 'IN' });
    expect(likely('avk')).toEqual({ language: 'avk', script: 'Latn', region: '001' });
    expect(likely('zh-Hans')).toBeUndefined();
    expect(likely('qaa')).toBeUndefined();
});

test('an alias is found by its type', () => {
    expect(legacy('i-klingon')).toBe('tlh');
    expect(legacy('art-lojban')).toBeUndefined();
    expect(rule('art-lojban')).toBe('jbo');
    expect(rule('und-yu')).toBe('und-RS,und-ME');
    expect(rule('no')).toBeUndefined();
});

test.each([
    ['iw', 'he'],
    ['IW-il', 'he-IL'],
    ['eng', 'en'],
    ['cmn-TW', 'zh-TW'],
    ['tl', 'fil'],
    ['no', 'no'],
    ['nb', 'nb'],
    ['no-bok', 'nb'],
    ['no-NO-nynorsk', 'nn-NO'],
    ['sh', 'sr-Latn'],
    ['sh-Arab-AQ', 'sr-Arab-AQ'],
    ['cnr-AL', 'sr-AL'],
    ['i-default', 'en-x-i-default'],
    ['zh-cmn-Hans', 'zh-Hans'],
    ['art-lojban', 'jbo'],
    ['zh-hakka', 'hak'],
    ['zh-yue-HK', 'yue-HK'],
    ['zh-cmn-CN', 'zh-CN'],
    ['en-840', 'en-US'],
    ['und-Qaai', 'und-Zinh'],
    ['el-polytoni', 'el-polyton'],
    ['sgn-BR', 'bzs'],
    ['und-aaland', 'und-AX'],
    ['sv-aaland', 'sv-AX'],
    ['fi-FI-aaland', 'fi-FI'],
    ['ja-Latn-fonipa-hepburn-heploc', 'ja-Latn-alalc97-fonipa'],
    ['ja-Latn-alalc97-hepburn-heploc', 'ja-Latn-alalc97'],
    ['de-fonipa-1996', 'de-1996-fonipa'],
    ['ru-SU', 'ru-RU'],
    ['hy-SU', 'hy-AM'],
    ['en-SU', 'en-RU'],
    ['und-SU', 'und-RU'],
    ['sr-Latn-YU', 'sr-Latn-RS'],
    ['uz-Cyrl-SU', 'uz-Cyrl-UZ'],
    ['qaa-SU', 'qaa-RU'],
    ['iw-u-nu-hebr-ca-hebrew', 'he-u-nu-hebr-ca-hebrew'],
    ['x-ours', 'und-x-ours'],
    ['Hant-TW', 'und-Hant-TW'],
    ['latn', 'und-Latn'],
])('%s is %s in the canonical form of CLDR', (text, expected) => {
    const id = canonical(Tag.parse(text));
    const subtags = [id.language ?? 'und', id.script, id.region, ...id.variants, id.rest];
    expect(subtags.filter((subtag) => subtag !== undefined).join('-')).toBe(expected);
});

test.each([
    ['en-yue', 'unregistered', 'yue'],
    ['Abcd-Latn', 'malformed', 'Latn'],
    ['qaa', 'no_likely_subtags', 'qaa'],
    ['i-klingon', 'no_likely_subtags', 'tlh'],
    ['xyz-DE', 'no_likely_subtags', 'xyz'],
])('%s cannot be maximized or minimized', (text, kind, subtag) => {
    expect(refusal(() => Tag.parse(text).maximize())).toEqual([kind, subtag]);
    expect(refusal(() => Tag.parse(text).minimize())).toEqual([kind, subtag]);
});

test('a first subtag of four letters can make a tag too long', () => {
    const long = Tag.parse(`abcd-x-${Array(13).fill('abcdefgh').join('-')}-ab`);
    expect(refusal(() => canonical(long))).toEqual(['too_long', '']);
});

test('what is taken away needs no room', () => {
    const long = Tag.parse(`en-x-${Array(13).fill('abcdefgh').join('-')}-abcdef`);
    expect(long.minimize().text).toBe(long.text);
    expect(refusal(() => long.maximize())).toEqual(['too_long', '']);
});

test('a message says which language', () => {
    expect(new TagError('no_likely_subtags', 'qaa').message).toBe(
        'no script or region is known to be likely for "qaa"',
    );
});

test('a tag with its script and region keeps them, whatever its language', () => {
    const id = { language: 'xyz', script: 'Latn', region: 'US', variants: [], rest: undefined };
    expect(maximized(id)).toEqual(id);
});

// Every key of the `tags` line and every twenty-fifth language of the bitmap, and some with a
// region added that CLDR does not pair with them.
test('a likely tag comes back the same', () => {
    const keys = keysOf(TAGS);
    for (let at = 0; at < 26 ** 3; at += 25) {
        const word = [Math.floor(at / 676), Math.floor(at / 26) % 26, at % 26]
            .map((letter) => String.fromCharCode(97 + letter))
            .join('');
        if (three(word) !== undefined) {
            keys.push(word);
        }
    }
    let read = 0;
    keys.forEach((key, at) => {
        for (const text of at % 10 === 0 ? [key, `${key}-AQ`] : [key]) {
            let tag: Tag;
            try {
                tag = Tag.parse(text);
            } catch {
                continue;
            }
            const max = tag.maximize();
            const min = tag.minimize();
            expect(min.maximize().text, text).toBe(max.text);
            expect(max.minimize().text, text).toBe(min.text);
            read++;
        }
    });
    expect(read).toBeGreaterThan(800);
});
