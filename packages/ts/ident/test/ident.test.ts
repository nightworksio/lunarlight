import { describe, expect, test } from 'vitest';

import { utf8 } from '@nightworksio/lunarlight-shared';

import { tables } from '../../tools/files.ts';
import {
    ATEXT,
    COUNTRIES,
    Dialling,
    EXIT,
    GTIN_LENGTHS,
    Gtin,
    HIDDEN,
    IBAN_LENGTHS,
    Iban,
    IdentError,
    KINDS,
    Kvk,
    LEAST_PHONE_DIGITS,
    MOST_BYTES,
    MOST_PHONE_DIGITS,
    MOST_PREFIX_DIGITS,
    PHONE_SEPARATORS,
    POSTCODE_UNISSUED,
    Phone,
    Postcode,
    RESTRICTED,
    SCHEMES,
    SEPARATORS,
    SPACES,
    TRUNK,
    TRUNK_DIGIT,
    Vat,
    called,
    countryOfIso,
    countryOfPrefix,
    elevenTest,
    isoOf,
    mod97And10,
    realDate,
    says,
} from '../src/index.ts';
import {
    capitals,
    compact,
    decimal,
    digits,
    luhn,
    mod11And10,
    mod97,
    modulo,
    weighted,
} from '../src/text.ts';

/** What a test that was handed nothing it can test does. */
function fail(): never {
    throw new Error('the test was handed nothing it can test');
}

/** The kind `read` refuses `text` for. */
function refused(read: (text: string) => unknown, text: string): string {
    try {
        read(text);
    } catch (error) {
        return (error as IdentError).kind;
    }
    return 'read';
}

test('the tables are the Rust crate’s', () => {
    expect(tables('ident')).toEqual({
        ATEXT,
        COUNTRIES,
        EXIT,
        GTIN_LENGTHS,
        HIDDEN,
        IBAN_LENGTHS,
        KINDS: KINDS.map((kind) => [kind, says(kind)]),
        LEAST_PHONE_DIGITS,
        MOST_BYTES,
        MOST_PHONE_DIGITS,
        MOST_PREFIX_DIGITS,
        PHONE_SEPARATORS,
        POSTCODE_UNISSUED,
        RESTRICTED,
        SCHEMES,
        SEPARATORS,
        SPACES,
        TRUNK,
        TRUNK_DIGIT,
    });
});

describe('an error', () => {
    test('says which identifier and what, without the text', () => {
        const error = new IdentError('iban', 'check');
        expect(error.message).toBe('not an IBAN: its check digits do not hold');
        expect(error.name).toBe('IdentError');
        expect(error.scheme).toBe('iban');
        expect(error).toBeInstanceOf(Error);
        expect(new IdentError('postcode', 'unissued').message).toBe(
            'not a Dutch postcode: a part of it is one that is never given out',
        );
        try {
            Phone.read('+31 6 1234 567X');
        } catch (thrown) {
            expect(String(thrown)).not.toContain('1234');
        }
        expect(says('national')).toBe(
            'it is not written in international form, and is no national number where it is read',
        );
        expect(JSON.parse(JSON.stringify(new IdentError('iban', 'check').said))).toEqual({
            id: 'ident.refused',
            arguments: {
                scheme: { id: 'ident.scheme.iban', arguments: {} },
                fault: { id: 'ident.kind.check', arguments: {} },
            },
        });
        expect(called('vat')).toBe('VAT number');
        expect(called('kvk')).toBe('KvK number');
    });
});

describe('text', () => {
    test('spaces and separators go and letters become capitals', () => {
        const text = ' nl91 abna-0417.1643 00\t';
        expect(compact(text, 'iban', 'alphanumeric')).toBe('NL91ABNA0417164300');
        expect(compact('8+', 'vat', 'vat')).toBe('8+');
        expect(compact('8*', 'vat', 'vat')).toBe('8*');
        expect(() => compact('8_', 'vat', 'vat')).toThrow('holds a character');
        expect(() => compact('1+', 'gtin', 'alphanumeric')).toThrow('holds a character');
        expect(() => compact('1é', 'gtin', 'digits')).toThrow('holds a character');
        expect(() => compact(' - . ', 'gtin', 'digits')).toThrow('nothing but spaces');
        const long = '1'.repeat(MOST_BYTES);
        expect(compact(long, 'kvk', 'digits')).toBe(long);
        expect(() => compact(`${long} `, 'kvk', 'digits')).toThrow('longer than any');
        // The bytes of UTF-8 are counted, not the characters.
        expect(() => compact(' '.repeat(33), 'kvk', 'digits')).toThrow('longer than any');
        expect(() => compact(' '.repeat(32), 'kvk', 'digits')).toThrow('nothing but spaces');
    });

    test('the sums are the standards’', () => {
        expect(decimal('0407')).toBe(407);
        expect(modulo('12345678901234567890', 97)).toBe(Number(12345678901234567890n % 97n));
        expect(modulo('5', 0)).toBe(0);
        expect(weighted('123', [3, 2, 1])).toBe(10);
        expect(weighted('1234', [3, 2, 1])).toBe(10);
        expect(luhn('79927398713')).toBe(0);
        expect(luhn('79927398710')).toBe(7);
        expect(luhn('18')).toBe(0);
        expect(luhn('59')).toBe(0);
        expect(mod11And10('136695976')).toBe(true);
        expect(mod11And10('136695978')).toBe(false);
        expect(mod11And10('33392005961')).toBe(true);
        expect(mod97('3214282912345698765432161182')).toBe(1);
        expect(mod97('A')).toBe(10);
        expect(mod97('Z9')).toBe(359 % 97);
        expect(mod97And10('3214282912345698765432161182')).toBe(1);
        expect(mod97And10('Z9')).toBe(359 % 97);
        expect(mod97And10('')).toBe(0);
        for (const refused of ['z9', '1 2', '12-3', 'é', '12\n']) {
            expect(mod97And10(refused), refused).toBeUndefined();
        }
    });

    test('the 11-test is nine digits weighed to a multiple of eleven', () => {
        for (const passes of ['111222333', '123456782', '999999990', '000000012', '000000000']) {
            expect(elevenTest(utf8(passes)), passes).toBe(true);
        }
        for (const fails of [
            '123456789',
            '123456781',
            '12345678',
            '1234567820',
            '0123456782',
            '12345678a',
            // A letter, and a mark below the digits, that weigh as a digit would, to a multiple of
            // eleven.
            '12345678S',
            "12345678'",
            '1234.5678',
            '123456782\n',
            '',
        ]) {
            expect(elevenTest(utf8(fails)), fails).toBe(false);
        }
    });

    test('a date is one the calendar has', () => {
        // 29 February is in 2000 and not in 1900, in every fourth year, and in no other.
        expect(realDate(2000, 2, 29)).toBe(true);
        expect(realDate(2024, 2, 29)).toBe(true);
        expect(realDate(1900, 2, 29)).toBe(false);
        expect(realDate(2100, 2, 29)).toBe(false);
        expect(realDate(2023, 2, 29)).toBe(false);
        expect(realDate(2023, 2, 28)).toBe(true);
        expect(realDate(2023, 13, 1)).toBe(false);
        expect(realDate(2023, 0, 1)).toBe(false);
        expect(realDate(2023, 1, 0)).toBe(false);
        expect(realDate(2023, 1, 1)).toBe(true);
        // Only whole numbers the Rust crate can be given are a date: no fraction, nothing negative.
        expect(realDate(0, 1, 1)).toBe(true);
        expect(realDate(0xffff_ffff, 1, 1)).toBe(true);
        expect(realDate(2024, 0xffff_ffff, 1)).toBe(false);
        for (const [year, month, day] of [
            [2024, 1, 1.5],
            [2024.5, 1, 1],
            [2024, 1.5, 1],
            [-1, 1, 1],
            [2024, -1, 1],
            [2 ** 32, 1, 1],
            [Number.NaN, 1, 1],
        ] as const) {
            expect(realDate(year, month, day), `${year}-${month}-${day}`).toBe(false);
        }
    });

    test('each month ends on its own last day', () => {
        const lengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for (const [at, last] of lengths.entries()) {
            expect(realDate(2026, at + 1, last), String(at + 1)).toBe(true);
            expect(realDate(2026, at + 1, last + 1), String(at + 1)).toBe(false);
        }
    });

    test('digits and capitals are all of a text, and one at least', () => {
        expect(digits('0189')).toBe(true);
        expect(capitals('AZ')).toBe(true);
        for (const text of ['', 'A1', '1A', 'a', '/', ':']) {
            expect(digits(text), text).toBe(false);
        }
        for (const text of ['', 'N1', '1N', 'a', '@', '[']) {
            expect(capitals(text), text).toBe(false);
        }
    });
});

describe('a GTIN', () => {
    test('is written at its own length, and is the same item at fourteen', () => {
        const twelve = Gtin.read('036000291452');
        const thirteen = Gtin.read('0036000291452');
        expect(twelve.text).not.toBe(thirteen.text);
        expect(twelve.fourteen()).toBe('00036000291452');
        expect(thirteen.fourteen()).toBe(twelve.fourteen());
        expect(String(Gtin.read('978-0-471-11709-4'))).toBe('9780471117094');
    });

    test('every check digit is found by its weights', () => {
        for (let every = 0; every <= 9; every += 1) {
            const text = `629104150021${String(every)}`;
            expect(
                refused((text) => Gtin.read(text), text),
                text,
            ).toBe(every === 3 ? 'read' : 'check');
        }
        // A digit changed in any place, each weight in turn, is refused.
        const digits = '6291041500213';
        for (let at = 0; at < digits.length; at += 1) {
            const digit = (Number(digits.charAt(at)) + 1) % 10;
            const changed = digits.slice(0, at) + String(digit) + digits.slice(at + 1);
            expect(
                refused((text) => Gtin.read(text), changed),
                changed,
            ).toBe('check');
        }
    });
});

describe('an IBAN', () => {
    test('is written electronically and printed in fours', () => {
        const iban = Iban.read('nl91 abna 0417 1643 00');
        expect(String(iban)).toBe('NL91ABNA0417164300');
        expect(iban.printed()).toBe('NL91 ABNA 0417 1643 00');
        expect(Iban.read('NO9386011117947').printed()).toBe('NO93 8601 1117 947');
    });

    test('every country of the registry has one length', () => {
        const codes = IBAN_LENGTHS.map(([code]) => code);
        expect(codes).toEqual([...codes].sort());
        expect(new Set(codes).size).toBe(codes.length);
        for (const [code, length] of IBAN_LENGTHS) {
            expect(length, code).toBeGreaterThanOrEqual(15);
            expect(length, code).toBeLessThanOrEqual(34);
        }
    });
});

describe('a VAT number', () => {
    test('Greece is EL in a number and GR in ISO 3166', () => {
        expect(isoOf('EL')).toBe('GR');
        expect(isoOf('XI')).toBe('GB');
        expect(isoOf('NL')).toBe('NL');
        expect(countryOfPrefix('el')).toBe('EL');
        expect(countryOfPrefix('GR')).toBeUndefined();
        expect(countryOfIso('gr')).toBe('EL');
        expect(countryOfIso('EL')).toBeUndefined();
        expect(countryOfIso('GB')).toBeUndefined();
        expect(countryOfIso('XI')).toBeUndefined();
        expect(countryOfIso('nl')).toBe('NL');
        // Only ASCII's letters fold: Unicode's capitals of a dotless i and a long s are I and S.
        for (const code of ['\u0131t', '\u017fe', '\u0131T', '\u017fI']) {
            expect(countryOfIso(code), code).toBeUndefined();
            expect(countryOfPrefix(code), code).toBeUndefined();
        }
        expect(COUNTRIES).toHaveLength(28);
        const vat = Vat.read('GR 094 259 216');
        expect(vat.country).toBe('EL');
        expect(vat.number).toBe('094259216');
        expect(String(vat)).toBe('EL094259216');
    });

    test('a Belgian check is 97 less the rest, and never 00, 98 or 99', () => {
        // 00000097 leaves nothing modulo 97, so its check is 97; 00000096 leaves 96, and 00000095
        // 95, so theirs are 1 and 2. 00, 98 and 99 make the same sums, and are none.
        expect(Vat.read('BE0000009797').text).toBe('BE0000009797');
        expect(Vat.read('BE0000009601').text).toBe('BE0000009601');
        for (const number of ['BE0000009700', 'BE0000009698', 'BE0000009599']) {
            expect(
                refused((text) => Vat.read(text), number),
                number,
            ).toBe('check');
        }
    });

    test('a birth number whose rest leaves 10 ends in 0 only before 1985', () => {
        // 841231005 and 040101005 each leave 10 modulo 11, which no digit checks: born on 31
        // December 1984 the number ends in 0, and born from 1985 on no such number is given out.
        expect(Vat.read('CZ8412310050').text).toBe('CZ8412310050');
        expect(Vat.read('SK8412310050').text).toBe('SK8412310050');
        // Ten digits whose year is 54 are of the 1900s: 540101000 leaves 10 too.
        expect(Vat.read('CZ5401010000').text).toBe('CZ5401010000');
        for (const number of ['CZ8501011300', 'CZ0401010050']) {
            expect(
                refused((text) => Vat.read(text), number),
                number,
            ).toBe('check');
        }
    });

    test('is read in a country with its prefix or without', () => {
        expect(Vat.readIn('NL', 'NL000099998B57').text).toBe('NL000099998B57');
        expect(Vat.readIn('NL', '000099998B57').text).toBe('NL000099998B57');
        expect(Vat.readIn('EL', 'GR094259216').text).toBe('EL094259216');
        expect(Vat.readIn('EL', 'EL94259216').text).toBe('EL094259216');
        expect(refused((text) => Vat.readIn('BE', text), 'NL004495445B01')).toBe('length');
        // `GR` is Greece's alone.
        expect(refused((text) => Vat.readIn('NL', text), 'GR094259216')).toBe('length');
    });

    test('a French number whose key is FR is read whole without its prefix', () => {
        // FR is a key of two letters, which 732829338 takes: read as the prefix, it leaves nine
        // digits, which are no French number.
        expect(Vat.readIn('FR', 'FR732829338').text).toBe('FRFR732829338');
        expect(Vat.readIn('FR', 'FRFR732829338').text).toBe('FRFR732829338');
        expect(Vat.read('FRFR732829338').text).toBe('FRFR732829338');
        // Where neither reading is a number, the one without the prefix says why: eleven digits
        // that fail their check, not thirteen characters.
        expect(refused((text) => Vat.readIn('FR', text), 'FR12345678901')).toBe('check');
    });
});

describe('a number of the Chamber of Commerce and a postcode', () => {
    test('are written one way', () => {
        expect(String(Kvk.read('6959 9084'))).toBe('69599084');
        const postcode = Postcode.read('2601dc');
        expect(String(postcode)).toBe('2601 DC');
        expect(postcode.digits).toBe('2601');
        expect(postcode.letters).toBe('DC');
    });
});

describe('a phone number', () => {
    const netherlands = Dialling.of(31) ?? fail();

    test('a plan holds its code and its prefixes', () => {
        expect(netherlands).toMatchObject({ code: 31, trunk: '0', exit: '00' });
        expect(Dialling.of(0)).toBeUndefined();
        expect(Dialling.of(1000)).toBeUndefined();
        expect(Dialling.of(31.5)).toBeUndefined();
        expect(Dialling.of(1)?.code).toBe(1);
        expect(Dialling.of(999)?.code).toBe(999);
        expect(netherlands.withTrunk('')?.trunk).toBe('');
        expect(netherlands.withTrunk('0000')?.trunk).toBe('0000');
        expect(netherlands.withTrunk('00000')).toBeUndefined();
        expect(netherlands.withTrunk('0a')).toBeUndefined();
        expect(netherlands.withExit('0011')).toMatchObject({ code: 31, trunk: '0', exit: '0011' });
        expect(netherlands.withExit('')).toBeUndefined();
        expect(netherlands.withExit('00000')).toBeUndefined();
        expect(netherlands.withExit('+')).toBeUndefined();
        expect(netherlands.withTrunk('8')?.withExit('810')).toMatchObject({
            code: 31,
            trunk: '8',
            exit: '810',
        });
    });

    test('is written in international form, and dialled as each country dials it', () => {
        const phone = Phone.readIn('06 1234 5678', netherlands);
        expect(String(phone)).toBe('+31612345678');
        expect(phone.digits).toBe('31612345678');
        expect(phone.dialledFrom(netherlands)).toBe('0612345678');
        expect(phone.dialledFrom(Dialling.of(32) ?? fail())).toBe('0031612345678');
        expect(Phone.read('+31 (0)6 12345678').text).toBe('+31612345678');
        // A trunk digit in brackets is no part of an exit prefix.
        expect(Phone.readIn('0(0)31 6 12345678', netherlands).text).toBe('+31031612345678');
        expect(refused((text) => Phone.read(text), '0612345678')).toBe('national');
        expect(refused((text) => Phone.readIn(text, netherlands), '0')).toBe('length');
        expect(refused((text) => Phone.read(text), '+1234567')).toBe('read');
        expect(refused((text) => Phone.read(text), '+123456')).toBe('length');
        expect(refused((text) => Phone.read(text), '+123456789012345')).toBe('read');
        expect(refused((text) => Phone.read(text), '+1234567890123456')).toBe('length');
        expect(refused((text) => Phone.read(text), `+${'1'.repeat(MOST_BYTES)}`)).toBe('too_long');
        expect(refused((text) => Phone.read(text), '+31 6 12345678 😀')).toBe('character');
    });
});
