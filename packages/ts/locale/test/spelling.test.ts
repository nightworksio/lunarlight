import { expect, test } from 'vitest';

import { LONGEST, Spelling, Tag, TagError } from '../src/index.ts';

const EVERY = [Spelling.POSIX, Spelling.ANDROID, Spelling.UNDERSCORED];

/** `text` as a tag in `spelling`, after checking that reading it gives the tag back. */
function spell(spelling: Spelling, text: string): string {
    const tag = Tag.parse(text);
    const written = spelling.write(tag);
    expect(spelling.read(written).text, written).toBe(tag.text);
    return written;
}

/** The tag `text` reads as, after checking that writing it gives `written`. */
function read(spelling: Spelling, text: string, written: string): string {
    const tag = spelling.read(text);
    expect(spelling.write(tag), text).toBe(written);
    return tag.text;
}

/** The kind and the part of what `answer` is refused with. */
function refusal(answer: () => unknown): [string, string] {
    try {
        answer();
    } catch (error) {
        if (error instanceof TagError) {
            return [error.kind, error.subtag];
        }
        throw error;
    }
    throw new Error('it was not refused');
}

const malformed = (part: string) => ['malformed', part];
const unspellable = (part: string) => ['unspellable', part];

test('a language is spelled as its system does', () => {
    expect(spell(Spelling.UNDERSCORED, 'pt-BR')).toBe('pt_BR');
    expect(spell(Spelling.UNDERSCORED, 'zh-Hant-TW')).toBe('zh_Hant_TW');
    expect(spell(Spelling.POSIX, 'pt-BR')).toBe('pt_BR');
    expect(spell(Spelling.POSIX, 'es-419')).toBe('es_419');
    expect(spell(Spelling.POSIX, 'nl')).toBe('nl');
    expect(spell(Spelling.ANDROID, 'ro')).toBe('ro');
    expect(spell(Spelling.ANDROID, 'pt-BR')).toBe('pt-rBR');
    expect(spell(Spelling.ANDROID, 'fil-PH')).toBe('fil-rPH');
    expect(spell(Spelling.ANDROID, 'es-419')).toBe('b+es+419');
    expect(spell(Spelling.ANDROID, 'sr-Latn')).toBe('b+sr+Latn');
    expect(spell(Spelling.ANDROID, 'sr-Latn-RS')).toBe('b+sr+Latn+RS');
    expect(spell(Spelling.ANDROID, 'de-CH-1901')).toBe('b+de+CH+1901');
    expect(spell(Spelling.ANDROID, 'de-1996')).toBe('b+de+1996');
    expect(EVERY.map(String)).toEqual(['posix', 'android', 'underscored']);
});

test('a gettext modifier is a script or a variant', () => {
    expect(spell(Spelling.POSIX, 'sr-Latn')).toBe('sr@latin');
    expect(spell(Spelling.POSIX, 'sr-Cyrl-RS')).toBe('sr_RS@cyrillic');
    expect(spell(Spelling.POSIX, 'ks-Deva-IN')).toBe('ks_IN@devanagari');
    expect(spell(Spelling.POSIX, 'ku-Arab')).toBe('ku@arabic');
    expect(spell(Spelling.POSIX, 'ca-valencia')).toBe('ca@valencia');
    expect(spell(Spelling.POSIX, 'ca-ES-valencia')).toBe('ca_ES@valencia');
    expect(spell(Spelling.POSIX, 'de-1996')).toBe('de@1996');
    const posix = (text: string, written: string) => read(Spelling.POSIX, text, written);
    expect(posix('sr@latin', 'sr@latin')).toBe('sr-Latn');
    expect(posix('sr_RS@latin', 'sr_RS@latin')).toBe('sr-Latn-RS');
    expect(posix('uz@cyrillic', 'uz@cyrillic')).toBe('uz-Cyrl');
    expect(posix('be@tarask', 'be@tarask')).toBe('be-tarask');
    expect(posix('ca_ES@valencia', 'ca_ES@valencia')).toBe('ca-ES-valencia');
    expect(posix('SR_rs@LATIN', 'sr_RS@latin')).toBe('sr-Latn-RS');
});

test('a UTF-8 codeset is read and never written', () => {
    const posix = (text: string, written: string) => read(Spelling.POSIX, text, written);
    expect(posix('pt_BR.UTF-8', 'pt_BR')).toBe('pt-BR');
    expect(posix('pt_BR.utf8', 'pt_BR')).toBe('pt-BR');
    expect(posix('sr_RS.UTF-8@latin', 'sr_RS@latin')).toBe('sr-Latn-RS');
    expect(posix('nl.U_T_F_8', 'nl')).toBe('nl');
    const refused = (text: string) => refusal(() => Spelling.POSIX.read(text));
    expect(refused('de_DE.ISO-8859-1')).toEqual(unspellable('ISO-8859-1'));
    expect(refused('ja_JP.eucJP')).toEqual(unspellable('eucJP'));
    expect(refused('nl.utf')).toEqual(unspellable('utf'));
    expect(refused('nl.utf88')).toEqual(unspellable('utf88'));
    expect(refused('nl.UTF-8.x')).toEqual(unspellable('UTF-8.x'));
    expect(refused('pt_BR.')).toEqual(malformed(''));
    expect(refused('pt_BR.@latin')).toEqual(malformed(''));
});

test('a POSIX name with no tag is refused', () => {
    const refused = (text: string) => refusal(() => Spelling.POSIX.read(text));
    expect(refused('de_DE@euro')).toEqual(unspellable('euro'));
    expect(refused('sr@ijekavianlatin')).toEqual(unspellable('ijekavianlatin'));
    expect(refused('sr@Latn')).toEqual(unspellable('Latn'));
    expect(refused('C')).toEqual(unspellable('C'));
    expect(refused('C.UTF-8')).toEqual(unspellable('C'));
    expect(refused('POSIX')).toEqual(unspellable('POSIX'));
    // Each reads as a grandfathered tag, whose parts mean nothing apart.
    expect(refused('zh@hakka')).toEqual(unspellable('zh-hakka'));
    expect(refused('art@lojban')).toEqual(unspellable('art-lojban'));
    expect(refused('')).toEqual(malformed(''));
    expect(refused('@latin')).toEqual(malformed(''));
    expect(refused('c')).toEqual(malformed('c'));
    expect(refused('abcd')).toEqual(malformed('abcd'));
    expect(refused('n1')).toEqual(malformed('n1'));
    expect(refused('pt-BR')).toEqual(malformed('pt-BR'));
    expect(refused('pt_BRA')).toEqual(malformed('BRA'));
    expect(refused('zh_Hant_TW')).toEqual(malformed('Hant_TW'));
    expect(refused('sr@')).toEqual(malformed(''));
    expect(refused('sr@latin@x')).toEqual(malformed('latin@x'));
    expect(refused('sr@lat-in')).toEqual(malformed('lat-in'));
});

test('a tag without a POSIX name is refused', () => {
    const refused = (text: string) => refusal(() => Spelling.POSIX.write(Tag.parse(text)));
    expect(refused('zh-Hant-TW')).toEqual(unspellable('Hant'));
    expect(refused('sr-Latn-ekavsk')).toEqual(unspellable('ekavsk'));
    expect(refused('de-1996-fonipa')).toEqual(unspellable('fonipa'));
    expect(refused('de-u-co-phonebk')).toEqual(unspellable('u-co-phonebk'));
    expect(refused('en-x-ours')).toEqual(unspellable('x-ours'));
    expect(refused('x-klingon')).toEqual(unspellable('x-klingon'));
    expect(refused('i-klingon')).toEqual(unspellable('i-klingon'));
    expect(refused('zh-yue-HK')).toEqual(unspellable('yue'));
    expect(refused('abcde')).toEqual(unspellable('abcde'));
    expect(refused('xx-latin')).toEqual(unspellable('latin'));
    expect(refused('xx-cyrillic')).toEqual(unspellable('cyrillic'));
    expect(refused('xx-arabic')).toEqual(unspellable('arabic'));
});

test('an Android qualifier is read in either form', () => {
    const android = (text: string, written: string) => read(Spelling.ANDROID, text, written);
    expect(android('pt', 'pt')).toBe('pt');
    expect(android('pt-rBR', 'pt-rBR')).toBe('pt-BR');
    expect(android('PT-Rbr', 'pt-rBR')).toBe('pt-BR');
    expect(android('b+pt+BR', 'pt-rBR')).toBe('pt-BR');
    expect(android('B+SR+latn', 'b+sr+Latn')).toBe('sr-Latn');
    expect(android('b+es+419', 'b+es+419')).toBe('es-419');
    expect(android('b+car', 'b+car')).toBe('car');
    expect(android('b+car+VE', 'b+car+VE')).toBe('car-VE');
});

test('an Android qualifier with no tag is refused', () => {
    const refused = (text: string) => refusal(() => Spelling.ANDROID.read(text));
    // Android reads `car` alone as the car dock.
    expect(refused('car')).toEqual(malformed('car'));
    expect(refused('CAR-rVE')).toEqual(malformed('CAR'));
    expect(refused('p')).toEqual(malformed('p'));
    expect(refused('abcd')).toEqual(malformed('abcd'));
    expect(refused('pt-BR')).toEqual(malformed('BR'));
    expect(refused('pt-')).toEqual(malformed(''));
    expect(refused('pt-rB')).toEqual(malformed('rB'));
    expect(refused('pt-rBRA')).toEqual(malformed('rBRA'));
    expect(refused('pt-r12')).toEqual(malformed('r12'));
    expect(refused('es-r419')).toEqual(malformed('r419'));
    expect(refused('pt-rBR-x')).toEqual(malformed('rBR-x'));
    expect(refused('b+pt-BR')).toEqual(malformed('pt-BR'));
    expect(refused('b+')).toEqual(malformed(''));
    expect(refused('b+zh+yue')).toEqual(unspellable('yue'));
    expect(refused('b+i+klingon')).toEqual(unspellable('i-klingon'));
    expect(refused('b+de+1996+fonipa')).toEqual(unspellable('fonipa'));
    expect(refused('b+en+u+ca+buddhist')).toEqual(unspellable('u-ca-buddhist'));
});

test('a tag without an Android qualifier is refused', () => {
    const refused = (text: string) => refusal(() => Spelling.ANDROID.write(Tag.parse(text)));
    expect(refused('zh-yue')).toEqual(unspellable('yue'));
    expect(refused('abcde-DE')).toEqual(unspellable('abcde'));
    expect(refused('sl-rozaj-biske')).toEqual(unspellable('biske'));
    expect(refused('en-US-x-twain')).toEqual(unspellable('x-twain'));
    expect(refused('x-ours')).toEqual(unspellable('x-ours'));
    expect(refused('en-GB-oed')).toEqual(unspellable('en-GB-oed'));
});

test('an underscored name holds every tag', () => {
    expect(spell(Spelling.UNDERSCORED, 'x-klingon')).toBe('x_klingon');
    expect(spell(Spelling.UNDERSCORED, 'i-klingon')).toBe('i_klingon');
    expect(spell(Spelling.UNDERSCORED, 'de-1996-u-co-phonebk')).toBe('de_1996_u_co_phonebk');
    expect(read(Spelling.UNDERSCORED, 'ZH_hant_tw', 'zh_Hant_TW')).toBe('zh-Hant-TW');
    expect(refusal(() => Spelling.UNDERSCORED.read('pt_BR-x'))).toEqual(malformed('BR-x'));
    expect(refusal(() => Spelling.UNDERSCORED.read('pt__BR'))[0]).toBe('malformed');
});

test('a name that is no language is refused', () => {
    for (const spelling of EVERY) {
        expect(refusal(() => spelling.read(''))[0]).toBe('malformed');
        expect(refusal(() => spelling.read('auth.php'))[0]).toBe('malformed');
    }
});

test('a long text is refused before it is read', () => {
    const longest = `b+${'a'.repeat(LONGEST - 2)}`;
    expect(refusal(() => Spelling.ANDROID.read(longest))[0]).toBe('malformed');
    for (const spelling of EVERY) {
        expect(refusal(() => spelling.read(`${longest}a`))).toEqual(['too_long', '']);
    }
    const error = new TagError('unspellable', 'euro');
    expect(error.message).toBe('"euro" cannot be said both in a language tag and in that spelling');
});

test('whatever is read comes back', () => {
    // Every text of up to four characters from an alphabet that has each separator of every
    // system: whatever is read is written and read back as the same tag.
    const alphabet = ['a', 'B', 'r', 'c', '1', '_', '-', '+', '@', '.'];
    const texts = [''];
    let longest = [''];
    for (let length = 0; length < 4; length += 1) {
        longest = longest.flatMap((text) => alphabet.map((character) => text + character));
        texts.push(...longest);
    }
    let read = 0;
    for (const text of texts) {
        for (const spelling of EVERY) {
            let tag: Tag;
            try {
                tag = spelling.read(text);
            } catch (error) {
                expect(error).toBeInstanceOf(TagError);
                continue;
            }
            expect(spelling.read(spelling.write(tag)).text, `${spelling.system} ${text}`).toBe(
                tag.text,
            );
            read += 1;
        }
    }
    expect(read).toBeGreaterThan(100);
});

test('whatever is written comes back', () => {
    const languages = ['nl', 'fil', 'car', 'abcde'];
    const rest = [
        '',
        '-Latn',
        '-Hant',
        '-BE',
        '-419',
        '-Cyrl-RS',
        '-1996',
        '-valencia',
        '-latin',
        '-ES-valencia',
        '-Latn-1996',
        '-1996-fonipa',
        '-u-ca-buddhist',
        '-x-ours',
        '-yue',
    ];
    let written = 0;
    for (const language of languages) {
        for (const more of rest) {
            let tag: Tag;
            try {
                tag = Tag.parse(`${language}${more}`);
            } catch (error) {
                expect(error).toBeInstanceOf(TagError);
                continue;
            }
            for (const spelling of EVERY) {
                let text: string;
                try {
                    text = spelling.write(tag);
                } catch (error) {
                    expect(error).toBeInstanceOf(TagError);
                    continue;
                }
                expect(spelling.read(text).text, text).toBe(tag.text);
                written += 1;
            }
        }
    }
    expect(written).toBeGreaterThan(60);
});
