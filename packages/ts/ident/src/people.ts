// The VAT numbers that are a person's number: Bulgaria's, Czechia's, Latvia's and Slovakia's give
// a person their citizen's or foreigner's number, whose check reads a birth date.

import { type Checked, digitIs, digitsOf, so } from './checked.ts';
import { decimal, digits, modulo, realDate, weighted } from './text.ts';

/** The number the two digits from `at` write. */
function two(number: string, at: number): number {
    return decimal(number.slice(at, at + 2));
}

// Bulgaria: a company's nine digits; or ten, a citizen's EGN, a foreigner's PNF or anyone else's
// number, which holds where any of the three checks does.
export function bulgaria(number: string): Checked {
    if (number.length !== 9 && number.length !== 10) {
        return 'length';
    }
    if (!digits(number)) {
        return 'form';
    }
    // Each sum weighs every digit but the last, the check digit, which is past its weights.
    if (number.length === 9) {
        const check = weighted(number, [1, 2, 3, 4, 5, 6, 7, 8]) % 11;
        return digitIs(
            number,
            8,
            (check === 10 ? weighted(number, [3, 4, 5, 6, 7, 8, 9, 10]) % 11 : check) % 10,
        );
    }
    const held = (expected: number) => digitIs(number, 9, expected) === undefined;
    // A citizen's EGN: a birth date, its month past 20 in the 1800s and past 40 from 2000, and a
    // check of its own. Of the three centuries, 2000 alone is a leap year.
    const month = two(number, 2);
    const [leaps, born]: readonly [boolean, number] =
        month >= 41 ? [true, month - 40] : month >= 21 ? [false, month - 20] : [false, month];
    const egn =
        realDate(leaps, two(number, 0), born, two(number, 4)) &&
        held((weighted(number, [2, 4, 8, 5, 10, 9, 7, 3, 6]) % 11) % 10);
    // A foreigner's PNF.
    const pnf = held(weighted(number, [21, 19, 17, 13, 11, 9, 7, 3, 1]) % 10);
    // Anyone else's: 11 less the weighted sum, modulo 11, where 10 is no digit and holds for none.
    const other = held((11 - (weighted(number, [4, 3, 2, 7, 6, 5, 4, 3, 2]) % 11)) % 11);
    return so(egn || pnf || other, 'check');
}

const CZECH = [8, 7, 6, 5, 4, 3, 2];

// Czechia: a company's eight digits, the first not 9; nine starting with 6, a special number;
// and otherwise a person's birth number.
export function czechia(number: string): Checked {
    if (number.length < 8 || number.length > 10) {
        return 'length';
    }
    if (!digits(number)) {
        return 'form';
    }
    if (number.length === 8) {
        // 11 less the sum of the seven before it, where 11 is written as 1 and 10 as 0: modulo 10,
        // each of them.
        return (
            so(!number.startsWith('9'), 'unissued') ??
            digitIs(number, 7, (11 - (weighted(number, CZECH) % 11)) % 10)
        );
    }
    if (number.length === 9 && number.startsWith('6')) {
        // 8 less 10 less the sum, modulo 11, modulo 10: the sum and 8, modulo 10.
        const left = weighted(number.slice(1, 8), CZECH) % 11;
        return digitIs(number, 8, (left + 8) % 10);
    }
    return birthNumber(number);
}

// A Czech or Slovak birth number: a birth date, its month past 50 for a woman and past 20 when a
// day's numbers ran out, nine digits for one born before 1954, and ten from then on, which are a
// multiple of 11 but for a last digit of 0 where the rest leave 10.
function birthNumber(number: string): Checked {
    const ten = number.length === 10;
    // Nine digits were given out until 1954, so nine from 54 to 79 are none, nine from 80 are of
    // the 1800s, and ten run from 1954 to 2053. The century tells a date apart only on 29 February
    // of its year 00, which 2000 has and 1900 does not: ten digits' 00 is 2000, and nine's 1900.
    const year = two(number, 0);
    const month = (two(number, 2) % 50) % 20;
    return (
        so(ten || year < 54 || year >= 80, 'unissued') ??
        so(realDate(ten, year, month, two(number, 4)), 'unissued') ??
        (ten ? digitIs(number, 9, modulo(number.slice(0, 9), 11) % 10) : undefined)
    );
}

// Latvia: eleven digits. A company's starts with 4 to 9, and its weighted sum leaves 3; a
// person's code holds a birth date, but one given out since 2017, which starts with 32 and holds
// none, and its last digit is the check of the others.
export function latvia(number: string): Checked {
    const shape = digitsOf(number, 11);
    if (shape !== undefined) {
        return shape;
    }
    if (number.charAt(0) > '3') {
        return so(weighted(number, [9, 1, 4, 8, 3, 10, 2, 5, 7, 6, 1]) % 11 === 3, 'check');
    }
    if (!number.startsWith('32')) {
        // The seventh digit is the century, from 0 for the 1800s: 2 is the 2000s, whose year 00
        // is a leap year, as every fourth century's is.
        const leaps = decimal(number.charAt(6)) % 4 === 2;
        if (!realDate(leaps, two(number, 4), two(number, 2), two(number, 0))) {
            return 'unissued';
        }
    }
    const sum = weighted(number, [10, 5, 8, 4, 2, 1, 6, 3, 7, 9]) + 1;
    return digitIs(number, 10, (sum % 11) % 10);
}

// Slovakia: ten digits, a person's birth number; or a company's, its first not 0, its third 2,
// 3, 4, 7, 8 or 9, and a multiple of 11.
export function slovakia(number: string): Checked {
    return (
        digitsOf(number, 10) ??
        (birthNumber(number) === undefined
            ? undefined
            : (so(!number.startsWith('0'), 'unissued') ??
              so('234789'.includes(number.charAt(2)), 'unissued') ??
              so(modulo(number, 11) === 0, 'check')))
    );
}
