// Why a text is not the identifier it was read as, by the names each scheme and each kind have in
// every language, and the words the Rust crate says them in.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

/** The identifiers this package reads, each by the name a caller and a vector know it by. */
export type Scheme = 'gtin' | 'iban' | 'vat' | 'kvk' | 'postcode' | 'phone';

/** What each scheme is called after "the", in the order the Rust crate declares them. */
const CALLED: Readonly<Record<Scheme, string>> = {
    gtin: 'GTIN',
    iban: 'IBAN',
    vat: 'VAT number',
    kvk: 'KvK number',
    postcode: 'postcode',
    phone: 'phone number',
};

/** What each scheme is called in a sentence. */
const NAMED: Readonly<Record<Scheme, () => Message>> = {
    gtin: () => messages.schemeGtin(),
    iban: () => messages.schemeIban(),
    vat: () => messages.schemeVat(),
    kvk: () => messages.schemeKvk(),
    postcode: () => messages.schemePostcode(),
    phone: () => messages.schemePhone(),
};

/**
 * Every scheme, in the order the Rust crate declares them: its name, what it is called after
 * "the", and what it is called in a sentence.
 */
export const SCHEMES: readonly (readonly [Scheme, string, string])[] = Object.entries(CALLED).map(
    ([name, called]) => [name as Scheme, called, NAMED[name as Scheme]().english] as const,
);

/** What `scheme` is called after "the": `IBAN`, `VAT number`. */
export function called(scheme: Scheme): string {
    return CALLED[scheme];
}

/**
 * What is wrong with a text, in the order the checks are made: the first that fails is the one
 * named. None holds a part of the text, as an account, a phone number or the VAT number of a sole
 * trader is a person's data, and an error is the thing most often printed.
 */
export type Kind =
    | 'too_long'
    | 'character'
    | 'empty'
    | 'country'
    | 'length'
    | 'form'
    | 'unissued'
    | 'check'
    | 'national';

/** What each kind says, without which identifier, in the order the Rust crate declares them. */
const SAID: Readonly<Record<Kind, () => Message>> = {
    too_long: () => messages.kindTooLong(),
    character: () => messages.kindCharacter(),
    empty: () => messages.kindEmpty(),
    country: () => messages.kindCountry(),
    length: () => messages.kindLength(),
    form: () => messages.kindForm(),
    unissued: () => messages.kindUnissued(),
    check: () => messages.kindCheck(),
    national: () => messages.kindNational(),
};

/** Every kind, in the order the checks are made, with what it says. */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(SAID).map(
    ([name, message]) => [name as Kind, message().english] as const,
);

/** What `kind` says, without which identifier. */
export function says(kind: Kind): string {
    return SAID[kind]().english;
}

/** Why a text is not the identifier it was read as: `not an IBAN: its check digits do not hold`. */
export class IdentError extends Error implements Says {
    override readonly name = 'IdentError';
    /** The identifier the text was read as. */
    readonly scheme: Scheme;
    /** What is wrong, the same in every language. */
    readonly kind: Kind;
    /** What it says, in no language. */
    readonly said: Said;

    /** @internal */
    constructor(scheme: Scheme, kind: Kind) {
        const message = messages.refused(NAMED[scheme](), SAID[kind]());
        super(message.english);
        this.scheme = scheme;
        this.kind = kind;
        this.said = message.said;
    }
}
