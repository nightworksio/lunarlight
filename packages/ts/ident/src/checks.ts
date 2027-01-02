// Each member state's check of its VAT numbers, as its tax administration publishes it: what is
// wrong with a number after its prefix, or nothing where it holds.

import { utf8 } from '@nightworksio/lunarlight-shared';

import { type Checked, digitIs, digitsOf, so } from './checked.ts';
import { bulgaria, czechia, latvia, slovakia } from './people.ts';
import {
    capitals,
    decimal,
    digits,
    elevenTest,
    luhn,
    mod11And10,
    mod97,
    modulo,
    values,
    weighted,
} from './text.ts';
import type { Country } from './vat.ts';

/** What is wrong with `number`, the digits and letters after the prefix of `country`. */
export function check(country: Country, number: string): Checked {
    return CHECKS[country](number);
}

/** `length` digits, the first of them not a zero. */
// A number of zeros alone, which no state issues though its sum passes.
function issued(number: string): Checked {
    return so(/[1-9]/.test(number), 'unissued');
}

function noLeadingZero(number: string, length: number): Checked {
    return digitsOf(number, length) ?? so(!number.startsWith('0'), 'unissued');
}

// Austria: `U` and eight digits, the last a Luhn check of the seven before it, counted from 4.
function austria(number: string): Checked {
    const rest = number.slice(1);
    return (
        so(number.length === 9, 'length') ??
        so(number.startsWith('U') && digits(rest), 'form') ??
        digitIs(rest, 7, (16 - luhn(rest.slice(0, 7))) % 10)
    );
}

// Belgium: ten digits, starting with 0 or 1, whose last two are 97 less what the first eight leave
// modulo 97: from 01 to 97, so that eight that are a multiple of 97 take 97, and never 00, 98 or 99,
// which make the same sum modulo 97.
function belgium(number: string): Checked {
    return (
        digitsOf(number, 10) ??
        so(/^[01]/.test(number), 'unissued') ??
        so(/[1-9]/.test(number), 'unissued') ??
        so(decimal(number.slice(8)) === 97 - modulo(number.slice(0, 8), 97), 'check')
    );
}

// What each digit in an even place counts for, from 0 to 9: 1, 0, 5, 7, 9, 13, 15, 17, 19 and 21,
// each written as one character of base 36.
const CYPRIOT = '10579DFHJL';
const LETTERS = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ';

// Cyprus: eight digits and a letter, the letter the check of the digits, each even place read
// through the table. A number starting with 12 is never given out.
function cyprus(number: string): Checked {
    const eight = number.slice(0, 8);
    if (number.length !== 9) {
        return 'length';
    }
    const sum = values(eight).reduce(
        (sum, digit, at) =>
            sum + (at % 2 === 0 ? Number.parseInt(CYPRIOT.charAt(digit), 36) : digit),
        0,
    );
    return (
        so(digits(eight) && capitals(number.charAt(8)), 'form') ??
        so(!eight.startsWith('12'), 'unissued') ??
        so(number.charAt(8) === LETTERS.charAt(sum % 26), 'check')
    );
}

// Germany: nine digits, the first not 0, by ISO 7064's MOD 11,10.
function germany(number: string): Checked {
    return noLeadingZero(number, 9) ?? so(mod11And10(number), 'check');
}

// Denmark: eight digits, the first not 0, whose weighted sum is a multiple of 11.
function denmark(number: string): Checked {
    return (
        noLeadingZero(number, 8) ??
        so(weighted(number, [2, 7, 6, 5, 4, 3, 2, 1]) % 11 === 0, 'check')
    );
}

// Estonia: nine digits whose weighted sum is a multiple of 10.
function estonia(number: string): Checked {
    return (
        digitsOf(number, 9) ??
        issued(number) ??
        so(weighted(number, [3, 7, 1, 3, 7, 1, 3, 7, 1]) % 10 === 0, 'check')
    );
}

// Greece: nine digits, the last the check of the eight before it, each doubled from the left.
function greece(number: string): Checked {
    const sum = values(number.slice(0, 8)).reduce((sum, digit) => sum * 2 + digit, 0);
    return digitsOf(number, 9) ?? issued(number) ?? digitIs(number, 8, ((sum * 2) % 11) % 10);
}

const DNI = 'TRWAGMYFPDXBNJZSQVHLCKE';
const CIF = 'JABCDEFGHI';
// The letters a company's number starts with, each a kind of company.
const CIF_KINDS = 'ABCDEFGHJNPQRSUVW';

// Spain: nine characters. A resident's DNI is eight digits and a letter of their sum modulo 23;
// a foreigner's NIE starts with X, Y or Z, read as 0, 1 and 2; K, L and M start the numbers of
// other people, with the letter of the seven digits; and a company's CIF starts with its kind's
// letter, and ends with the Luhn check of its seven digits, as a digit or as a letter.
function spain(number: string): Checked {
    const seven = number.slice(1, 8);
    const first = number.charAt(0);
    const last = number.charAt(8);
    if (number.length !== 9) {
        return 'length';
    }
    if (!digits(seven)) {
        return 'form';
    }
    const letter = (value: number) => DNI.charAt(value % 23);
    if ('KLM'.includes(first)) {
        return so(last === letter(decimal(seven)), 'check');
    }
    if (digits(first)) {
        return so(last === letter(decimal(number.slice(0, 8))), 'check');
    }
    const lead = 'XYZ'.indexOf(first);
    if (lead >= 0) {
        return so(last === letter(lead * 10_000_000 + decimal(seven)), 'check');
    }
    if (CIF_KINDS.includes(first)) {
        const digit = (10 - luhn(`${seven}0`)) % 10;
        return so(last === String(digit) || last === CIF.charAt(digit), 'check');
    }
    return 'form';
}

// Finland: eight digits whose weighted sum is a multiple of 11.
function finland(number: string): Checked {
    return (
        digitsOf(number, 8) ??
        issued(number) ??
        so(weighted(number, [7, 9, 10, 5, 8, 4, 2, 1]) % 11 === 0, 'check')
    );
}

const FRENCH = '0123456789ABCDEFGHJKLMNPQRSTUVWXYZ';

// France: a key of two characters and the nine digits of the SIREN, which holds to Luhn but in
// Monaco, whose numbers start with 000.
function france(number: string): Checked {
    if (number.length !== 11) {
        return 'length';
    }
    const first = FRENCH.indexOf(number.charAt(0));
    const second = FRENCH.indexOf(number.charAt(1));
    const siren = number.slice(2);
    if (first < 0 || second < 0 || !digits(siren)) {
        return 'form';
    }
    if (!siren.startsWith('000') && luhn(siren) !== 0) {
        return 'check';
    }
    if (first < 10 && second < 10) {
        return so(decimal(number.slice(0, 2)) === (modulo(siren, 97) * 100 + 12) % 97, 'check');
    }
    // A key with a letter in it is read as a number: from 0 where it starts with a digit, and
    // from 240 where it starts with a letter.
    const key = first < 10 ? first * 24 + second - 10 : first * 34 + second - 100;
    return so((modulo(siren, 11) + 1 + Math.floor(key / 11)) % 11 === key % 11, 'check');
}

// Croatia: eleven digits, by ISO 7064's MOD 11,10.
function croatia(number: string): Checked {
    return digitsOf(number, 11) ?? so(mod11And10(number), 'check');
}

// Hungary: eight digits whose weighted sum is a multiple of 10.
function hungary(number: string): Checked {
    return (
        digitsOf(number, 8) ??
        issued(number) ??
        so(weighted(number, [9, 7, 3, 1, 9, 7, 3, 1]) % 10 === 0, 'check')
    );
}

const IRISH = 'WABCDEFGHIJKLMNOPQRSTUV';

// Ireland: seven digits and one or two letters, the first the check; or the old form, a digit, a
// letter, `+` or `*`, five digits and the check, read as the seven digits of a newer one.
function ireland(number: string): Checked {
    if (number.length !== 8 && number.length !== 9) {
        return 'length';
    }
    const head = number.slice(0, 7);
    const letters = number.slice(7);
    const old = head.slice(2);
    if (!digits(head.charAt(0)) || !digits(old)) {
        return 'form';
    }
    if (!Array.from(letters).every((letter) => IRISH.includes(letter))) {
        return 'form';
    }
    // The second place is a digit, a capital, `+` or `*`, as nothing else is read: seven digits
    // are the newer form, and the rest the old.
    const newer = digits(head);
    const seven = newer ? head : `0${old}${head.charAt(0)}`;
    const second = newer ? Math.max(IRISH.indexOf(letters.charAt(1)), 0) : 0;
    // The seven weighted 8 down to 2, and the second letter 9.
    const sum = values(seven).reduce((sum, digit, at) => sum + digit * (8 - at), second * 9);
    return so(letters.startsWith(IRISH.charAt(sum % 23)), 'check');
}

// Italy: eleven digits, a company of seven that are not all zeros, an office of three of those
// the revenue agency gives out, and a Luhn check.
function italy(number: string): Checked {
    const office = decimal(number.slice(7, 10));
    return (
        digitsOf(number, 11) ??
        so(/[1-9]/.test(number.slice(0, 7)), 'unissued') ??
        so((office >= 1 && office <= 100) || [120, 121, 888, 999].includes(office), 'unissued') ??
        so(luhn(number) === 0, 'check')
    );
}

// Lithuania: nine digits for a company, or twelve for one registered for a time, the one before
// the last a 1, and the last a check of the others by weights of 1 to 9, and by them again from
// the third where that leaves 10.
function lithuania(number: string): Checked {
    if (number.length !== 9 && number.length !== 12) {
        return 'length';
    }
    if (!digits(number)) {
        return 'form';
    }
    const last = number.length - 1;
    if (number.charAt(last - 1) !== '1') {
        return 'unissued';
    }
    const rest = values(number.slice(0, last));
    const sum = (from: number) =>
        rest.reduce((sum, digit, at) => sum + digit * (((at + from) % 9) + 1), 0);
    const first = sum(0) % 11;
    return digitIs(number, last, (first === 10 ? sum(2) % 11 : first) % 10);
}

// Luxembourg: eight digits, the first six modulo 89 the last two.
function luxembourg(number: string): Checked {
    return (
        digitsOf(number, 8) ??
        issued(number) ??
        so(modulo(number.slice(0, 6), 89) === decimal(number.slice(6)), 'check')
    );
}

// Malta: eight digits, the first not 0, whose weighted sum is a multiple of 37.
function malta(number: string): Checked {
    return (
        noLeadingZero(number, 8) ??
        so(weighted(number, [3, 4, 6, 7, 8, 9, 10, 1]) % 37 === 0, 'check')
    );
}

// The Netherlands: nine digits, `B` and a branch of two. A business's number holds to the
// 11-test; a sole trader's, given out since 2020 so that it is not their citizen's number, holds
// to MOD 97-10 with `NL` before it. A number holds where either check does.
function netherlands(number: string): Checked {
    if (number.length !== 12) {
        return 'length';
    }
    const nine = number.slice(0, 9);
    if (!digits(nine) || number.charAt(9) !== 'B' || !digits(number.slice(10))) {
        return 'form';
    }
    const eleven = elevenTest(utf8(nine));
    return (
        so(/[1-9]/.test(nine), 'unissued') ??
        so(!number.endsWith('00'), 'unissued') ??
        so(eleven || mod97(`NL${number}`) === 1, 'check')
    );
}

// Poland: ten digits whose weighted sum is a multiple of 11, -1 written as 10.
function poland(number: string): Checked {
    return (
        digitsOf(number, 10) ??
        issued(number) ??
        so(weighted(number, [6, 5, 7, 2, 3, 4, 5, 6, 7, 10]) % 11 === 0, 'check')
    );
}

// Portugal: nine digits, the first not 0, the last 11 less the weighted sum of the others.
function portugal(number: string): Checked {
    const sum = weighted(number, [9, 8, 7, 6, 5, 4, 3, 2]);
    return noLeadingZero(number, 9) ?? digitIs(number, 8, ((11 - (sum % 11)) % 11) % 10);
}

const ROMANIAN = [7, 5, 3, 2, 1, 7, 5, 3, 2];

// Romania: a company's CUI of 2 to 10 digits, the first not 0, the last the check of the others
// weighted from the right.
function romania(number: string): Checked {
    if (number.length < 2 || number.length > 10) {
        return 'length';
    }
    const last = number.length - 1;
    // The digits stand at the right of nine, as if zeros were before them, and the check digit
    // past the last weight weighs nothing.
    const weights = ROMANIAN.slice(ROMANIAN.length - last);
    return (
        so(digits(number), 'form') ??
        so(!number.startsWith('0'), 'unissued') ??
        digitIs(number, last, ((weighted(number, weights) * 10) % 11) % 10)
    );
}

// Sweden: twelve digits, ten of the company's by Luhn and a branch that is always 01.
function sweden(number: string): Checked {
    return (
        digitsOf(number, 12) ??
        so(number.endsWith('01'), 'unissued') ??
        issued(number.slice(0, 10)) ??
        so(luhn(number.slice(0, 10)) === 0, 'check')
    );
}

// Slovenia: eight digits, the first not 0, the last 11 less the weighted sum, 10 written as 0.
function slovenia(number: string): Checked {
    const check = 11 - (weighted(number, [8, 7, 6, 5, 4, 3, 2]) % 11);
    return noLeadingZero(number, 8) ?? digitIs(number, 7, check === 10 ? 0 : check);
}

// Northern Ireland: a government department's GD and a health authority's HA with three digits,
// below 500 and from 500; or nine digits, and three of a branch after them, whose weighted sum is
// a multiple of 97, or, from 100, leaves 42 or 55 as the newer numbers do.
function northernIreland(number: string): Checked {
    if (number.length === 5) {
        const letters = number.slice(0, 2);
        const rest = number.slice(2);
        return (
            so((letters === 'GD' || letters === 'HA') && digits(rest), 'form') ??
            so((letters === 'GD') === decimal(rest) < 500, 'unissued')
        );
    }
    if (number.length !== 9 && number.length !== 12) {
        return 'length';
    }
    // A branch's three digits after the nine weigh nothing.
    const left = weighted(number, [8, 7, 6, 5, 4, 3, 2, 10, 1]) % 97;
    const newer = decimal(number.slice(0, 3)) >= 100;
    return (
        so(digits(number), 'form') ??
        issued(number.slice(0, 9)) ??
        so(left === 0 || (newer && (left === 42 || left === 55)), 'check')
    );
}

const CHECKS: Readonly<Record<Country, (number: string) => Checked>> = {
    AT: austria,
    BE: belgium,
    BG: bulgaria,
    CY: cyprus,
    CZ: czechia,
    DE: germany,
    DK: denmark,
    EE: estonia,
    EL: greece,
    ES: spain,
    FI: finland,
    FR: france,
    HR: croatia,
    HU: hungary,
    IE: ireland,
    IT: italy,
    LT: lithuania,
    LU: luxembourg,
    LV: latvia,
    MT: malta,
    NL: netherlands,
    PL: poland,
    PT: portugal,
    RO: romania,
    SE: sweden,
    SI: slovenia,
    SK: slovakia,
    XI: northernIreland,
};
