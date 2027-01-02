// The edges of the data's readers, of likely subtags, names, ranges, headers and spellings that the
// vectors do not reach, each answered as the Rust crate answers it.
import { expect, test } from 'vitest';

import { RULES, find, line } from '../src/cldr.ts';
import {
    AcceptLanguage,
    Range,
    Spelling,
    Tag,
    TagError,
    isIso6391,
    shortened,
} from '../src/index.ts';
import { quick } from '../../tools/quick.ts';

/** What `answer` gives, or the kind and subtag of the error it throws. */
const said = (answer: () => unknown): unknown => {
    try {
        return answer();
    } catch (error) {
        return error instanceof TagError ? [error.kind, error.subtag] : error;
    }
};

test('a line the data does not have is empty, however short its kind', () => {
    expect(line('cldr 49\nlanguages-3 f', 'x')).toBe('');
    expect(line('cldr 49\nrtl Arab', 'rtl')).toBe('Arab');
});

test('a word is found when the one before the middle is short', () => {
    expect(find('a=v fx=', 'a')).toBe('v');
    expect(find('c= hx=vv', 'c')).toBe('');
    expect(find('a=v fx=', 'b')).toBeUndefined();
});

test('only a rule of variants has variants in its replacement', () => {
    const variant = /^(?:[0-9][0-9a-z]{3}|[0-9a-z]{5,8})$/i;
    const hasVariant = (tag: string) =>
        tag
            .split('-')
            .slice(1)
            .some((one) => variant.test(one));
    const adding = RULES.split(' ')
        .map((word) => word.split('=') as [string, string])
        .filter(([, replacement]) => replacement.split(',').some(hasVariant));
    expect(adding.length).toBeGreaterThan(0);
    expect(adding.filter(([type]) => !hasVariant(type))).toEqual([]);
});

test('a split region takes the one where the language is most likely spoken', () => {
    expect(
        ['und-Armn-SU', 'hy-SU', 'und-SU', 'und-Cyrl-YU', 'sr-Latn-YU'].map(
            (text) => Tag.parse(text).maximize().text,
        ),
    ).toEqual(['hy-Armn-AM', 'hy-Armn-AM', 'ru-Cyrl-RU', 'sr-Cyrl-RS', 'sr-Latn-RS']);
});

test('what a tag holds after its variants is kept whole by maximize and minimize', () => {
    const tag = Tag.parse('en-u-ca-gregory-x-private');
    expect([tag.maximize().text, tag.minimize().text]).toEqual([
        'en-Latn-US-u-ca-gregory-x-private',
        'en-u-ca-gregory-x-private',
    ]);
    expect(Tag.parse('en-u-ca-gregory-t-nl').canonical().text).toBe('en-t-nl-u-ca-gregory');
});

test('a tag whose language alone has nothing likely is as short as it is', () => {
    expect(Tag.parse('qaa-Latn-US').minimize().text).toBe('qaa-Latn-US');
    expect(Tag.parse('und-Qaaa-AA').maximize().text).toBe('en-Qaaa-AA');
    expect(Tag.parse('und-Latn-AA').minimize().text).toBe('en-AA');
});

test('a language is named by its language alone where nothing longer is named', () => {
    expect(Tag.parse('nl-Latn-NL').englishName()).toBe('Dutch');
    expect(Tag.parse('und-Qaaa-AA').englishName()).toBe('Unknown language');
    expect(Tag.named('VOLAPUK')?.text).toBe('vo');
    expect(Tag.named('ZULU')?.text).toBe('zu');
});

test('a code of ISO 639-1 is no longer than one', () => {
    expect([isIso6391('nl-BE'), isIso6391('nld'), isIso6391('')]).toEqual([false, false, false]);
});

test('a range finds each subtag after the one before it', () => {
    const matches = (range: string, tag: string) => Range.parse(range).matches(Tag.parse(tag));
    expect(matches('de-DE-DE', 'de-DE')).toBe(false);
    expect(matches('de-de', 'de-x-a')).toBe(false);
    expect(matches('*-DE', 'de-Latn-DE')).toBe(true);
    expect(matches('de-DE-1996', 'de-Latn-DE-1996')).toBe(true);
});

test('a header entry is a range and one weight after a `;`', () => {
    const ranges = (header: string) => AcceptLanguage.read(header).ranges.map(({ text }) => text);
    expect(ranges('en;xq=1')).toEqual([]);
    expect(ranges('en;q=1;x')).toEqual([]);
    expect(ranges(';q=0.5, de')).toEqual(['de']);
    const header = AcceptLanguage.read('en-US, en;q=0');
    expect(header.lookup(['en', 'en-US'].map((text) => Tag.parse(text)))?.text).toBe('en-US');
    expect(header.lookup([Tag.parse('en')])).toBeUndefined();
});

test('a text is told as Android only by a `b+` at its start or an `r` region', () => {
    expect(
        ['xb+y', 'en-b+x', 'en-rB', 'en-rBR', 'en'].map((text) =>
            said(() => {
                const [tag, spelling] = Spelling.readAny(text);
                return [tag.text, spelling.system];
            }),
        ),
    ).toEqual([
        ['malformed', 'xb+y'],
        ['malformed', 'b+x'],
        ['en-RB', 'bcp47'],
        ['en-BR', 'android'],
        ['en', 'bcp47'],
    ]);
    expect(
        ['en-aRB', 'en-xRB', 'en-ARB', 'en-RBR'].map((text) =>
            said(() => Spelling.ANDROID.read(text).text),
        ),
    ).toEqual([['malformed', 'aRB'], ['malformed', 'xRB'], ['malformed', 'ARB'], 'en-BR']);
});

test('a POSIX language is of two or three letters', () => {
    expect(
        ['x_US', 'e1_US', '12_US', '.UTF-8', 'en_US.UTF_8', 'en_US.utf--8'].map((text) =>
            said(() => Spelling.POSIX.read(text).text),
        ),
    ).toEqual([
        ['malformed', 'x'],
        ['malformed', 'e1'],
        ['malformed', '12'],
        ['malformed', ''],
        'en-US',
        'en-US',
    ]);
});

test('a long text is too long whichever system it is told to be', () => {
    const long = 'a'.repeat(130);
    expect(
        [long, `b+${long}`, `en_${long}`, `en.${long}`, `en-rB${long}`].map((text) =>
            said(() => Spelling.readAny(text)),
        ),
    ).toEqual(Array.from({ length: 5 }, () => ['too_long', '']));
});

test('a text of many subtags is not copied once for each of them', () => {
    const many = quick(100_000, 1000);
    const left = shortened('ab-'.repeat(many));
    expect([left.length, left[1]?.length, left.at(-1)]).toEqual([many + 1, 3 * many - 1, 'ab']);
    expect(shortened('-a')).toEqual(['-a', '']);
});
