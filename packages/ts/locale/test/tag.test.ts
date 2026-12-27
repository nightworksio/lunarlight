import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { CANONICAL, SUBTAGS } from '../src/data.ts';
import {
    AcceptLanguage,
    Range,
    Spelling,
    Tag,
    TagError,
    fallbacks,
    filter,
    lookup,
} from '../src/index.ts';

const kind = (read: () => unknown) => {
    try {
        read();
    } catch (error) {
        return error instanceof TagError ? [error.kind, error.subtag] : error;
    }
    return 'read';
};

test('the registry is the one every implementation reads', () => {
    expect(CANONICAL).toBe(source('crates/lunarlight-locale/data/canonical.txt'));
    expect(SUBTAGS).toBe(source('crates/lunarlight-locale/data/subtags.txt'));
});

test('no replacement is itself replaced', () => {
    let read = 0;
    for (const [kind, before] of [
        ['tag', ''],
        ['language', ''],
        ['region', 'en-'],
    ] as const) {
        const line = CANONICAL.split('\n').find((one) => one.startsWith(`${kind} `)) ?? '';
        for (const word of line.split(' ').slice(1)) {
            const canonical = Tag.parse(`${before}${word.split('=')[0] ?? ''}`).canonical();
            expect(canonical.canonical().text, word).toBe(canonical.text);
            expect(canonical.text, word).not.toBe(`${before}${word.split('=')[0] ?? ''}`);
            read++;
        }
    }
    expect(read).toBeGreaterThan(100);
});

test('each error says what was wrong', () => {
    expect(new TagError('too_long').message).toBe('the language tag is longer than 128 bytes');
    expect(new TagError('malformed', 'a\n').message).toBe(
        '"a\\n" cannot be where it is in a language tag',
    );
    expect(new TagError('repeated', 'a').message).toBe('"a" is in the language tag twice');
    expect(new TagError('unregistered', 'a').message).toBe(
        '"a" is not in the registry of language subtags',
    );
    expect(new TagError('too_long')).toMatchObject({ name: 'TagError', subtag: '' });
    expect(new TagError('not_utf8').message).toBe('the language tag is not UTF-8');
});

test('a subtag in a message is quoted as the Rust crate quotes it', () => {
    const quoted = [
        ['en-\u00e9', '"\u00e9"'],
        ['en-\u0001', String.raw`"\u{1}"`],
        ['en-a/b', '"a/b"'],
        ['en-\u2028', String.raw`"\u{2028}"`],
        ['en-\u007f', String.raw`"\u{7f}"`],
        ['en-"\\', String.raw`"\"\\"`],
    ];
    for (const [text, subtag] of quoted) {
        const message = `${String(subtag)} cannot be where it is in a language tag`;
        expect(() => Tag.parse(String(text))).toThrow(expect.objectContaining({ message }));
    }
});

test('bytes are read as a tag where they are its UTF-8, and no more than 128 of them', () => {
    const bytes = (...held: number[]) => new Uint8Array(held);
    const text = (written: string) => new TextEncoder().encode(written);
    expect(Tag.fromBytes(text('nl-BE')).text).toBe('nl-BE');
    expect(Range.fromBytes(text('de-*-DE')).text).toBe('de-DE');
    expect(Spelling.POSIX.readBytes(text('pt_BR.UTF-8')).text).toBe('pt-BR');
    for (const read of [
        (held: Uint8Array) => Tag.fromBytes(held),
        (held: Uint8Array) => Range.fromBytes(held),
        (held: Uint8Array) => Spelling.POSIX.readBytes(held),
    ]) {
        expect(kind(() => read(bytes(0x6e, 0x6c, 0xff)))).toEqual(['not_utf8', '']);
        expect(kind(() => read(bytes(0xed, 0xa0, 0x80)))).toEqual(['not_utf8', '']);
        expect(kind(() => read(bytes(...Array<number>(129).fill(0xff))))).toEqual(['too_long', '']);
        expect(kind(() => read(bytes(0xef, 0xbb, 0xbf, 0x6e, 0x6c)))).toEqual([
            'malformed',
            '\ufeffnl',
        ]);
    }
    expect(kind(() => Tag.fromBytes(text('a'.repeat(128))))).toEqual([
        'malformed',
        'a'.repeat(128),
    ]);
});

test('a tag is no longer than 128 bytes of UTF-8', () => {
    expect(Tag.MOST_BYTES).toBe(128);
    expect(kind(() => Tag.parse('a'.repeat(129)))).toEqual(['too_long', '']);
    expect(kind(() => Tag.parse('é'.repeat(65)))).toEqual(['too_long', '']);
    expect(kind(() => Tag.parse('é'.repeat(64)))).toEqual(['malformed', 'é'.repeat(64)]);
    expect(kind(() => Range.parse('é'.repeat(65)))).toEqual(['too_long', '']);
});

test('a tag reads its parts and is written in the case the RFC recommends', () => {
    const tag = Tag.parse('ZH-hant-tw');
    expect([tag.text, String(tag), tag.language, tag.script, tag.region]).toEqual([
        'zh-Hant-TW',
        'zh-Hant-TW',
        'zh',
        'Hant',
        'TW',
    ]);
    expect(Tag.parse('en-x-OURS').privateUse).toBe('x-ours');
    expect(Tag.parse('en-a-bbb-X-ab').privateUse).toBe('x-ab');
    expect(Tag.parse('i-klingon').rest).toBe('i-klingon');
    expect(Tag.parse('i-klingon').privateUse).toBeUndefined();
    expect(Tag.parse('en').rest).toBeUndefined();
    expect(Tag.parse('x-a').language).toBeUndefined();
    expect(Tag.parse('sl-rozaj-biske-1994').variants).toEqual(['rozaj', 'biske', '1994']);
    expect(Tag.parse('zh-yue-cmn-abc-Hant').extlang).toBe('yue-cmn-abc');
    expect(Tag.parse('abcd-Latn').extlang).toBeUndefined();
});

test('what cannot be where it is in a tag is refused with the subtag', () => {
    expect(kind(() => Tag.parse('en-'))).toEqual(['malformed', '']);
    expect(kind(() => Tag.parse('en--GB'))).toEqual(['malformed', '']);
    expect(kind(() => Tag.parse('en-a'))).toEqual(['malformed', 'a']);
    expect(kind(() => Tag.parse('en-x'))).toEqual(['malformed', 'x']);
    expect(kind(() => Tag.parse('en-a-b'))).toEqual(['malformed', 'a']);
    expect(kind(() => Tag.parse('en-a-abcdefghi'))).toEqual(['malformed', 'a']);
    expect(kind(() => Tag.parse('en-x-abcdefghi'))).toEqual(['malformed', 'x']);
    expect(kind(() => Tag.parse('de-1996-1996'))).toEqual(['repeated', '1996']);
    expect(kind(() => Tag.parse('en-A-bb-a-cc'))).toEqual(['repeated', 'a']);
    expect(kind(() => Tag.parse('en-x-a-x-b'))).toBe('read');
    expect(kind(() => Tag.parse('abcdefghi'))).toEqual(['malformed', 'abcdefghi']);
    expect(kind(() => Tag.parse('en-a-bb-1-cc'))).toBe('read');
});

test('a tag is valid where each of its subtags is registered', () => {
    expect(
        kind(() => {
            Tag.parse('en-UK').validate();
        }),
    ).toEqual(['unregistered', 'UK']);
    expect(
        kind(() => {
            Tag.parse('zh-yue').validate();
        }),
    ).toBe('read');
    expect(
        kind(() => {
            Tag.parse('en-yue').validate();
        }),
    ).toEqual(['unregistered', 'yue']);
    expect(
        kind(() => {
            Tag.parse('ast').validate();
        }),
    ).toBe('read');
    expect(
        kind(() => {
            Tag.parse('aaq').validate();
        }),
    ).toBe('read');
    expect(
        kind(() => {
            Tag.parse('zzz').validate();
        }),
    ).toEqual(['unregistered', 'zzz']);
    expect(
        kind(() => {
            Tag.parse('zzz-Abcd').validate();
        }),
    ).toEqual(['unregistered', 'zzz']);
    expect(
        kind(() => {
            Tag.parse('de-Abcd').validate();
        }),
    ).toEqual(['unregistered', 'Abcd']);
    expect(
        kind(() => {
            Tag.parse('de-1901-abcde').validate();
        }),
    ).toEqual(['unregistered', 'abcde']);
    expect(
        kind(() => {
            Tag.parse('x-a').validate();
        }),
    ).toBe('read');
});

test('a canonical form that would be too long leaves the tag as it is', () => {
    // `bh` is `bih`, one byte longer than a tag of 128 bytes may be.
    const variants = Array.from({ length: 14 }, (_, at) => `v${String(at).padStart(7, '0')}`);
    const long = ['bh', ...variants].join('-');
    expect(long).toHaveLength(128);
    expect(Tag.parse('bh-v0000000').canonical().text).toBe('bih-v0000000');
    expect(Tag.parse(long).canonical().text).toBe(long);
    expect(Tag.parse('en-b-ccc-a-bbb-x-q').canonical().text).toBe('en-a-bbb-b-ccc-x-q');
    expect(Tag.parse('de-1901-1901x').canonical().text).toBe('de-1901-1901x');
});

test('a tag is a range for itself', () => {
    const range = Range.of(Tag.parse('nl-be'));
    expect(String(range)).toBe('nl-BE');
    expect(Range.parse('NL-be').text).toBe(range.text);
    expect(Range.parse('de-*-DE').text).toBe('de-DE');
    expect(Range.parse('*').text).toBe('*');
    expect(kind(() => Range.parse('de-'))).toEqual(['malformed', '']);
    expect(kind(() => Range.parse('d1'))).toEqual(['malformed', 'd1']);
    expect(kind(() => Range.parse('de-abcdefghi'))).toEqual(['malformed', 'abcdefghi']);
});

test('a range matches what is more specific than it', () => {
    const matches = (range: string, tag: string) => Range.parse(range).matches(Tag.parse(tag));
    expect(matches('de-DE', 'de-Latn-DE')).toBe(true);
    expect(matches('de-DE', 'de-DE-1996')).toBe(true);
    expect(matches('de-DE', 'de')).toBe(false);
    expect(matches('de-DE', 'de-x-DE')).toBe(false);
    expect(matches('*-CH', 'fr-CH')).toBe(true);
    expect(matches('de', 'fr')).toBe(false);
    expect(matches('de-1996-DE', 'de-DE-1996')).toBe(false);
});

test('filtering keeps each tag once, in the order of the ranges', () => {
    const tags = ['de', 'de-CH', 'fr-CH'].map((tag) => Tag.parse(tag));
    const ranges = ['*-CH', 'de'].map((range) => Range.parse(range));
    expect(filter(ranges, tags).map(String)).toEqual(['de-CH', 'fr-CH', 'de']);
    expect(lookup([Range.parse('*-CH')], tags)).toBeUndefined();
    expect(lookup([], tags)).toBeUndefined();
});

test('the fallbacks pass over what says nothing by itself, and what is no tag', () => {
    expect(fallbacks([Tag.parse('en-a-bbb-ccc'), Tag.parse('en')]).map(String)).toEqual([
        'en-a-bbb-ccc',
        'en-a-bbb',
        'en',
    ]);
    expect(fallbacks([Tag.parse('en-1996-1996a')]).map(String)).toEqual([
        'en-1996-1996a',
        'en-1996',
        'en',
    ]);
    expect(fallbacks([Tag.parse('en-a-bb-cc-1-dd')]).map(String)).toEqual([
        'en-a-bb-cc-1-dd',
        'en-a-bb-cc',
        'en-a-bb',
        'en',
    ]);
});

test('a header is read for what it asks, whatever it holds', () => {
    const read = (header: string) => {
        const accept = AcceptLanguage.read(header);
        return [accept.ranges.map(String), accept.refused.map(String)];
    };
    expect(AcceptLanguage.MOST_ENTRIES).toBe(32);
    expect(read('nl;q=1., en;q=1.000, de;Q=0.5, fr;q=0, *;q=0, it;q=1.5, es;q=0.1234')).toEqual([
        ['nl', 'en', 'de'],
        ['fr'],
    ]);
    expect(read('nl;q=.5, en;q=0.5;x=1, de ; q=0.25 , fr;q=2, pt;q=0.')).toEqual([['de'], ['pt']]);
    expect(read('\tnl\t, en_GB, ;q=1, sv;q=0.5x')).toEqual([['nl'], []]);
    expect(read(`${'x1,'.repeat(31)}nl,en`)).toEqual([['nl'], []]);
    expect(read(`${',x1'.repeat(31)},nl`)).toEqual([[], []]);
});

test('a header handed over as bytes passes over an entry that is not UTF-8, and counts it', () => {
    const read = (...held: (string | number)[]) => {
        const bytes = held.flatMap((one) =>
            typeof one === 'number' ? [one] : Array.from(new TextEncoder().encode(one)),
        );
        const accept = AcceptLanguage.readBytes(new Uint8Array(bytes));
        return [accept.ranges.map(String), accept.refused.map(String)];
    };
    expect(read('nl-BE, ', 0xff, 0xfe, ', en;q=0.5, fr;q=0')).toEqual([['nl-BE', 'en'], ['fr']]);
    expect(read(0xff)).toEqual([[], []]);
    expect(read()).toEqual([[], []]);
    expect(read(...Array<(string | number)[]>(32).fill([0xff, ',']).flat(), 'nl')).toEqual([
        [],
        [],
    ]);
    expect(read(...Array<(string | number)[]>(31).fill([0xff, ',']).flat(), 'nl,en')).toEqual([
        ['nl'],
        [],
    ]);
});

test('what a header refuses most specifically is not chosen', () => {
    const tags = ['de-CH', 'de', 'en'].map((tag) => Tag.parse(tag));
    expect(AcceptLanguage.read('de, de-CH;q=0').lookup(tags)?.text).toBe('de');
    expect(AcceptLanguage.read('de-CH, de;q=0').lookup(tags)?.text).toBe('de-CH');
    expect(AcceptLanguage.read('de;q=0, *').lookup(tags)).toBeUndefined();
    expect(AcceptLanguage.read('fr, de;q=0').lookup(tags)).toBeUndefined();
});

test('what a tag is refused for is kept private in what the refusal says', () => {
    expect(JSON.stringify(new TagError('malformed', 'x_y').said)).toBe(
        '{"id":"locale.tag.malformed","arguments":{"subtag":null}}',
    );
    expect(JSON.stringify(new TagError('too_long').said)).toBe(
        '{"id":"locale.tag.too_long","arguments":{"most":128}}',
    );
});
