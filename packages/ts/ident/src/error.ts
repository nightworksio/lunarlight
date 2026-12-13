// Why a text is not the identifier it was read as, by the names each scheme and each kind have in
// every language, and the words the Rust crate says them in.

/** The identifiers this package reads, each by the name a caller and a vector know it by. */
export type Scheme = 'gtin' | 'iban' | 'vat' | 'kvk' | 'postcode' | 'phone';

/** What each scheme is called after "the", and in a sentence, in the order the Rust crate declares them. */
const CALLED: Readonly<Record<Scheme, readonly [string, string]>> = {
    gtin: ['GTIN', 'a GTIN'],
    iban: ['IBAN', 'an IBAN'],
    vat: ['VAT number', 'an EU VAT number'],
    kvk: ['KvK number', 'a KvK number'],
    postcode: ['postcode', 'a Dutch postcode'],
    phone: ['phone number', 'a phone number'],
};

/**
 * Every scheme, in the order the Rust crate declares them: its name, what it is called after
 * "the", and what it is called in a sentence.
 */
export const SCHEMES: readonly (readonly [Scheme, string, string])[] = Object.entries(CALLED).map(
    ([name, [called, sentence]]) => [name as Scheme, called, sentence] as const,
);

/** What `scheme` is called after "the": `IBAN`, `VAT number`. */
export function called(scheme: Scheme): string {
    return CALLED[scheme][0];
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
const WORDS: Readonly<Record<Kind, string>> = {
    too_long: 'the text is longer than any is written',
    character: 'it holds a character none is written with',
    empty: 'it holds nothing but spaces and separators',
    country: "its country's code is not one that has them",
    length: 'it has more or fewer characters than one has',
    form: 'a character is not of the kind its place takes',
    unissued: 'a part of it is one that is never given out',
    check: 'its check digits do not hold',
    national: 'it is not written in international form, and is no national number where it is read',
};

/** Every kind, in the order the checks are made, with what it says. */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(WORDS) as [
    Kind,
    string,
][];

/** What `kind` says, without which identifier. */
export function says(kind: Kind): string {
    return WORDS[kind];
}

/** Why a text is not the identifier it was read as: `not an IBAN: its check digits do not hold`. */
export class IdentError extends Error {
    override readonly name = 'IdentError';
    /** The identifier the text was read as. */
    readonly scheme: Scheme;
    /** What is wrong, the same in every language. */
    readonly kind: Kind;

    /** @internal */
    constructor(scheme: Scheme, kind: Kind) {
        super(`not ${CALLED[scheme][1]}: ${says(kind)}`);
        this.scheme = scheme;
        this.kind = kind;
    }
}
