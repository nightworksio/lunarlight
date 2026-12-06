// An amount in whole minor units of its currency, never a float.

import type { Money } from '../statement.ts';

/**
 * The most minor units an amount holds either side of zero: fifteen digits, which a number holds
 * exactly, and more than any statement's balance.
 */
export const MOST_MINOR = 999_999_999_999_999;

/** The currency `code` names in capitals, where it is three ASCII letters. */
export function currency(code: string): string | undefined {
    return /^[A-Za-z]{3}$/.test(code) ? code.toUpperCase() : undefined;
}

/** How many decimals the amounts of `currency` have, as ISO 4217 says. */
export function exponent(currency: string): number {
    switch (currency) {
        case 'BIF':
        case 'CLP':
        case 'DJF':
        case 'GNF':
        case 'ISK':
        case 'JPY':
        case 'KMF':
        case 'KRW':
        case 'PYG':
        case 'RWF':
        case 'UGX':
        case 'UYI':
        case 'VND':
        case 'VUV':
        case 'XAF':
        case 'XOF':
        case 'XPF':
            return 0;
        case 'BHD':
        case 'IQD':
        case 'JOD':
        case 'KWD':
        case 'LYD':
        case 'OMR':
        case 'TND':
            return 3;
        case 'CLF':
        case 'UYW':
            return 4;
        default:
            return 2;
    }
}

/** `minor` units of `currency`, or nothing where it is past {@link MOST_MINOR}. */
export function money(minor: number, currency: string): Money | undefined {
    return Math.abs(minor) > MOST_MINOR ? undefined : { minor: minor + 0, currency };
}

/** `amount` turned the other way. */
export function negated({ minor, currency }: Money): Money {
    return { minor: -minor + 0, currency };
}

/** `amount` with the sign of a debit or of a credit, whatever it had. */
export function directed({ minor, currency }: Money, debit: boolean): Money {
    const magnitude = Math.abs(minor);
    return { minor: debit ? -magnitude + 0 : magnitude, currency };
}
