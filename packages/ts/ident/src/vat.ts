// The VAT identification numbers of the EU's member states, and of Northern Ireland, each by its
// state's own check.

import { upper } from '@nightworksio/lunarlight-shared';

import { check } from './checks.ts';
import { IdentError } from './error.ts';
import { compact } from './text.ts';

/**
 * A country whose VAT numbers are read, by the prefix its numbers are written with: each member
 * state of the EU, and Northern Ireland, whose goods trade within the EU's single market and
 * whose numbers are written with `XI`. Greece's prefix is `EL`, not its ISO 3166 code.
 */
export type Country =
    | 'AT'
    | 'BE'
    | 'BG'
    | 'CY'
    | 'CZ'
    | 'DE'
    | 'DK'
    | 'EE'
    | 'EL'
    | 'ES'
    | 'FI'
    | 'FR'
    | 'HR'
    | 'HU'
    | 'IE'
    | 'IT'
    | 'LT'
    | 'LU'
    | 'LV'
    | 'MT'
    | 'NL'
    | 'PL'
    | 'PT'
    | 'RO'
    | 'SE'
    | 'SI'
    | 'SK'
    | 'XI';

/**
 * Every country, in the order the Rust crate declares them, by its prefix and its code of ISO
 * 3166-1: Greece is `EL` and `GR`, and Northern Ireland `XI` and the United Kingdom's `GB`.
 */
export const COUNTRIES: readonly (readonly [Country, string])[] = (
    [
        'AT',
        'BE',
        'BG',
        'CY',
        'CZ',
        'DE',
        'DK',
        'EE',
        'EL',
        'ES',
        'FI',
        'FR',
        'HR',
        'HU',
        'IE',
        'IT',
        'LT',
        'LU',
        'LV',
        'MT',
        'NL',
        'PL',
        'PT',
        'RO',
        'SE',
        'SI',
        'SK',
        'XI',
    ] as const
).map((prefix) => [prefix, isoOf(prefix)] as const);

/**
 * The country's code of ISO 3166-1, as an address writes it: `GR` for Greece, and `GB` for
 * Northern Ireland, which ISO 3166-1 gives no code of its own.
 */
export function isoOf(country: Country): string {
    switch (country) {
        case 'EL':
            return 'GR';
        case 'XI':
            return 'GB';
        default:
            return country;
    }
}

/**
 * The country whose VAT numbers are written with `prefix`, in either case of ASCII's letters: `EL`,
 * not `GR`. A letter outside ASCII is none, though Unicode makes `ı` an `I` in capitals.
 */
export function countryOfPrefix(prefix: string): Country | undefined {
    const capitals = upper(prefix);
    return COUNTRIES.find(([country]) => country === capitals)?.[0];
}

/**
 * The country whose code of ISO 3166-1 is `code`, in either case of ASCII's letters: `GR` is
 * Greece, and `ſe`, whose long s Unicode makes an `S` in capitals, is none. `GB` is none, as the
 * United Kingdom is not Northern Ireland alone, and a number of Great Britain has no check here.
 */
export function countryOfIso(code: string): Country | undefined {
    const capitals = upper(code);
    return COUNTRIES.find(([country, iso]) => country !== 'XI' && iso === capitals)?.[0];
}

/**
 * The VAT identification number of a member state of the EU, or of Northern Ireland: the
 * country's prefix and its number, as VIES checks it. It is written in capitals, without spaces
 * or separators, Belgium's nine digits and Greece's eight with the zero in front that they gained.
 */
export class Vat {
    /** Its country. */
    readonly country: Country;
    /** The whole number, its prefix first. */
    readonly text: string;

    private constructor(country: Country, text: string) {
        this.country = country;
        this.text = text;
    }

    /**
     * The VAT number `text` writes, its prefix first. `GR` is read as Greece's prefix, as it is
     * Greece's code everywhere else, and written as `EL`. An {@link IdentError} says why a text is
     * none.
     */
    static read(text: string): Vat {
        const kept = compact(text, 'vat', 'vat');
        if (kept.length < 2) {
            throw new IdentError('vat', 'length');
        }
        const prefix = kept.slice(0, 2);
        const country = prefix === 'GR' ? 'EL' : countryOfPrefix(prefix);
        if (country === undefined) {
            throw new IdentError('vat', 'country');
        }
        return Vat.checked(country, kept.slice(2));
    }

    /**
     * The VAT number of `country` that `text` writes, with its prefix or without, as a form that
     * asks for a country beside it is filled in; Greece's with `GR` too.
     *
     * A number may itself start with its prefix's letters, as a French one whose key is `FR` does:
     * where the text is no number once they are read as the prefix, it is read whole. Where it is
     * no number either way, it is refused as it is without the prefix.
     */
    static readIn(country: Country, text: string): Vat {
        const kept = compact(text, 'vat', 'vat');
        for (const prefix of country === 'EL' ? [country, 'GR'] : [country]) {
            if (kept.startsWith(prefix)) {
                try {
                    return Vat.checked(country, kept.slice(prefix.length));
                } catch (error_) {
                    try {
                        return Vat.checked(country, kept);
                    } catch {
                        throw error_;
                    }
                }
            }
        }
        return Vat.checked(country, kept);
    }

    private static checked(country: Country, number: string): Vat {
        // The digits of a number given out before its state lengthened them, with the zero they
        // gained in front.
        const gained =
            (country === 'BE' && number.length === 9) || (country === 'EL' && number.length === 8);
        const written = gained ? `0${number}` : number;
        const refused = check(country, written);
        if (refused !== undefined) {
            throw new IdentError('vat', refused);
        }
        return new Vat(country, country + written);
    }

    /** The number after its country's prefix. */
    get number(): string {
        return this.text.slice(2);
    }

    /** The whole number, its prefix first. */
    toString(): string {
        return this.text;
    }
}
