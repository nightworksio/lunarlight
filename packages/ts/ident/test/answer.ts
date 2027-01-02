// What this package answers for a vector of `vectors/ident/`, whose shapes are written at the head
// of `crates/lunarlight-ident/tests/vectors.rs`. The kind of a case is its first directory, which
// `cases.ts` hands over as `kind`.

import { utf8 } from '@nightworksio/lunarlight-shared';

import { type Fields, fields, number, optional, text } from '../../tools/vectors.ts';
import {
    Dialling,
    Gtin,
    Iban,
    Kvk,
    Phone,
    Postcode,
    Vat,
    countryOfIso,
    elevenTest,
    IdentError,
    isoOf,
    mod97And10,
    realDate,
} from '../src/index.ts';

/** The plan a vector names, `{ code, trunk?, exit? }`, or `undefined` for one that is none. */
function dialling(value: unknown): Dialling | undefined {
    const { code, trunk, exit } = fields(value, ['code', 'trunk', 'exit']);
    let plan = Dialling.of(number(code));
    const asked = optional(trunk);
    if (asked !== undefined) {
        plan = plan?.withTrunk(asked);
    }
    const leaving = optional(exit);
    if (leaving !== undefined) {
        plan = plan?.withExit(leaving);
    }
    return plan;
}

/** The plan a vector names, which it says is one. */
function plan(value: unknown): Dialling {
    const plan = dialling(value);
    if (plan === undefined) {
        throw new TypeError(`${JSON.stringify(value)} is no plan`);
    }
    return plan;
}

/** The VAT number `written`, of the country whose ISO code is `iso` where it names one. */
function vat(written: string, iso: string | undefined): unknown {
    let read: Vat;
    if (iso === undefined) {
        read = Vat.read(written);
    } else {
        const country = countryOfIso(iso);
        if (country === undefined) {
            throw new IdentError('vat', 'country');
        }
        read = Vat.readIn(country, written);
    }
    return {
        written: read.text,
        country: read.country,
        iso: isoOf(read.country),
        number: read.number,
    };
}

/** The phone number `written`, read by the vector's plan, and dialled from its other. */
function phone(written: string, given: unknown, from: unknown): unknown {
    const read = given === undefined ? Phone.read(written) : Phone.readIn(written, plan(given));
    const answer: Record<string, unknown> = { written: read.text, digits: read.digits };
    if (from !== undefined) {
        answer['dialled'] = read.dialledFrom(plan(from));
    }
    return answer;
}

/**
 * The fields each kind of case reads beside its text, as the crate's runner reads them: a field of
 * another kind's is refused, where it would be passed over.
 */
const OWN: Readonly<Record<string, readonly string[]>> = {
    vat: ['country'],
    phone: ['plan', 'from'],
};

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    if (kind === 'dialling') {
        const held = dialling(rest);
        return held === undefined ? null : { code: held.code, trunk: held.trunk, exit: held.exit };
    }
    if (kind === 'date') {
        const { year, month, day } = fields(rest, ['year', 'month', 'day']);
        return realDate(number(year), number(month), number(day));
    }
    const {
        text: given,
        country,
        plan: read,
        from,
    } = fields(rest, ['text', ...(OWN[text(kind)] ?? [])]);
    const written = text(given);
    switch (text(kind)) {
        case 'eleven':
            return elevenTest(utf8(written));
        case 'mod97':
            return mod97And10(written) ?? null;
        case 'gtin': {
            const gtin = Gtin.read(written);
            return {
                written: gtin.text,
                fourteen: gtin.fourteen(),
                restricted: gtin.restricted() ?? null,
            };
        }
        case 'iban': {
            const iban = Iban.read(written);
            return {
                written: iban.text,
                printed: iban.printed(),
                country: iban.country,
                bban: iban.bban,
            };
        }
        case 'vat':
            return vat(written, optional(country));
        case 'kvk':
            return { written: Kvk.read(written).text };
        case 'postcode': {
            const postcode = Postcode.read(written);
            return { written: postcode.text, digits: postcode.digits, letters: postcode.letters };
        }
        case 'phone':
            return phone(written, read, from);
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}
