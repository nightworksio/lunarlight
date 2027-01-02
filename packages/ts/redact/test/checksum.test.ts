// What a checksum keeps of what a shape found: an IBAN by mod 97 and its country's length, a BSN by
// the 11-test.
import { expect, test } from 'vitest';

import { IBAN_LENGTHS, Iban } from '@nightworksio/lunarlight-ident';

import { CHECKSUMS, type Checksum, kept } from '../src/checksum.ts';
import { utf8 } from './texts.ts';

/**
 * The example of each country in SWIFT's IBAN Registry. Three of them, Nicaragua's, Russia's and São
 * Tomé's, carry check digits that do not hold, so theirs are worked out again here.
 */
const EXAMPLES = [
    'AD1200012030200359100100',
    'AE070331234567890123456',
    'AL47212110090000000235698741',
    'AT611904300234573201',
    'AZ21NABZ00000000137010001944',
    'BA391290079401028494',
    'BE68539007547034',
    'BG80BNBG96611020345678',
    'BH67BMAG00001299123456',
    'BI4210000100010000332045181',
    'BR1800360305000010009795493C1',
    'BY13NBRB3600900000002Z00AB00',
    'CH9300762011623852957',
    'CR05015202001026284066',
    'CY17002001280000001200527600',
    'CZ6508000000192000145399',
    'DE89370400440532013000',
    'DJ2100010000000154000100186',
    'DK5000400440116243',
    'DO28BAGR00000001212453611324',
    'EE382200221020145685',
    'EG380019000500000000263180002',
    'ES9121000418450200051332',
    'FI2112345600000785',
    'FK88SC123456789012',
    'FO6264600001631634',
    'FR1420041010050500013M02606',
    'GB29NWBK60161331926819',
    'GE29NB0000000101904917',
    'GI75NWBK000000007099453',
    'GL8964710001000206',
    'GR1601101250000000012300695',
    'GT82TRAJ01020000001210029690',
    'HN88CABF00000000000250005469',
    'HR1210010051863000160',
    'HU42117730161111101800000000',
    'IE29AIBK93115212345678',
    'IL620108000000099999999',
    'IQ98NBIQ850123456789012',
    'IS140159260076545510730339',
    'IT60X0542811101000000123456',
    'JO94CBJO0010000000000131000302',
    'KW81CBKU0000000000001234560101',
    'KZ86125KZT5004100100',
    'LB62099900000001001901229114',
    'LC55HEMM000100010012001200023015',
    'LI21088100002324013AA',
    'LT121000011101001000',
    'LU280019400644750000',
    'LV80BANK0000435195001',
    'LY83002048000020100120361',
    'MC5811222000010123456789030',
    'MD24AG000225100013104168',
    'ME25505000012345678951',
    'MK07250120000058984',
    'MN121234123456789123',
    'MR1300020001010000123456753',
    'MT84MALT011000012345MTLCAST001S',
    'MU17BOMM0101101030300200000MUR',
    'NI45BAPR00000013000003558124',
    'NL91ABNA0417164300',
    'NO9386011117947',
    'OM810180000001299123456',
    'PK36SCBL0000001123456702',
    'PL61109010140000071219812874',
    'PS92PALS000000000400123456702',
    'PT50000201231234567890154',
    'QA58DOHB00001234567890ABCDEFG',
    'RO49AAAA1B31007593840000',
    'RS35260005601001611379',
    'RU0304452522540817810538091310419',
    'SA0380000000608010167519',
    'SC18SSCB11010000000000001497USD',
    'SD2129010501234001',
    'SE4550000000058398257466',
    'SI56263300012039086',
    'SK3112000000198742637541',
    'SM86U0322509800000000270100',
    'SO211000001001000100141',
    'ST32000200010192194210112',
    'SV62CENR00000000000000700025',
    'TL380080012345678910157',
    'TN5910006035183598478831',
    'TR330006100519786457841326',
    'UA213223130000026007233566001',
    'VA59001123000012345678',
    'VG96VPVG0000012345678901',
    'XK051212012345678906',
    'YE15CBYE0001018861234567891234',
];

function held(checksum: Checksum, found: string): string | undefined {
    const length = kept(checksum, utf8(found));
    return length === undefined ? undefined : found.slice(0, length);
}

/** `iban` in groups of four, as ISO 13616 prints one. */
const printed = (iban: string) => iban.match(/.{1,4}/g)?.join(' ') ?? '';

test('each country has its example and its length', () => {
    expect(EXAMPLES.map((example) => example.slice(0, 2))).toEqual(
        IBAN_LENGTHS.map(([country]) => country),
    );
    for (const [at, example] of EXAMPLES.entries()) {
        expect(example.length, example).toBe(IBAN_LENGTHS[at]?.[1]);
        expect(held('iban', example)).toBe(example);
        expect(held('iban', printed(example))).toBe(printed(example));
    }
});

test('an IBAN with a character changed or two swapped is none', () => {
    for (const example of EXAMPLES) {
        for (let at = 4; at < example.length; at++) {
            const changed =
                example.slice(0, at) + (example[at] === '1' ? '2' : '1') + example.slice(at + 1);
            expect(held('iban', changed), `${example} at ${at}`).toBeUndefined();
        }
        if (example[2] !== example[3]) {
            const swapped = `${example.slice(0, 2)}${example[3]}${example[2]}${example.slice(4)}`;
            expect(held('iban', swapped), example).toBeUndefined();
        }
    }
});

test('check digits that are never given out are removed where the sum holds', () => {
    // Each passes MOD 97-10 where `02`, `98` and `97` do, which ident reads as no IBAN, and is still
    // a value that holds to the sum.
    for (const [given, never] of [
        ['NL02ABNA0417164350', 'NL99ABNA0417164350'],
        ['NL98ABNA0417164368', 'NL01ABNA0417164368'],
        ['NL97ABNA0417164386', 'NL00ABNA0417164386'],
    ] as const) {
        expect(held('iban', given)).toBe(given);
        expect(held('iban', never)).toBe(never);
        expect(() => Iban.read(never), never).toThrow(
            expect.objectContaining({ scheme: 'iban', kind: 'check' }),
        );
    }
});

test('what follows an IBAN in groups is left', () => {
    const belgian = 'BE68 5390 0754 7034';
    expect(held('iban', `${belgian} 2026`)).toBe(belgian);
    expect(held('iban', `${belgian} `)).toBe(belgian);
    const dutch = 'NL91 ABNA 0417 1643 00';
    expect(held('iban', `${dutch} EUR`)).toBe(dutch);
    const electronic = 'NL91ABNA0417164300';
    expect(held('iban', `${electronic} EUR`)).toBe(electronic);
});

test.each([
    // Longer than its country's IBAN, and shorter.
    'NL91ABNA04171643001',
    'NL91ABNA041716430',
    // Shorter, with a sum that holds as it stands.
    'NL58ABNA041716430',
    'NL91 ABNA 0417 1643 0012',
    // Glued to what follows it.
    'BE68539007547034x',
    // A space that is not between groups of four, and two.
    'NL91 ABN A0417164300',
    'NL91  ABNA 0417 1643 00',
    // In small letters, with no check digits, and with letters for them.
    'nl91abna0417164300',
    'NLABABNA0417164300',
    'NL9IABNA0417164300',
    'NL0SABNA0417164300',
    // No country, or one with no IBANs: the RF of a creditor's reference is checked by the same sum.
    'US64SVBKUS6S3300958879',
    'RF18539007547034',
    'N',
    '',
    'NL91ABNA0417164300\u00e9',
])('only a whole IBAN of its country in capitals is one: %j', (near) => {
    expect(held('iban', near)).toBeUndefined();
});

test('what follows the code of a country with no IBANs is not read, however long', () => {
    // A shape's pattern takes letters and digits past an IBAN's length, so what it finds is as long
    // as the run it is in, and 200 000 is more than one call takes as arguments.
    expect(kept('iban', utf8(`US64${'A'.repeat(200_000)}`))).toBeUndefined();
    expect(kept('iban', utf8(`NL91ABNA0417164300${'A'.repeat(200_000)}`))).toBeUndefined();
});

test('a BSN is nine digits that pass the 11-test', () => {
    for (const bsn of ['111222333', '123456782', '999999990', '000000012']) {
        expect(held('bsn', bsn)).toBe(bsn);
    }
    for (const near of [
        '123456789',
        '123456781',
        '000000000',
        '12345678',
        '1234567820',
        '0123456782',
        '12345678a',
        '1234.56.782',
        '',
        '12345678 ',
        '12345678\u00e9',
        '1'.repeat(1_000_000),
    ]) {
        expect(held('bsn', near), near.slice(0, 20)).toBeUndefined();
    }
});

test('the checksums are named as every language names them', () => {
    expect(CHECKSUMS).toEqual(['bsn', 'iban']);
});
