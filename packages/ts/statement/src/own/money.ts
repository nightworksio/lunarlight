// An amount in whole minor units of its currency, never a float.

import { upper } from '@nightworksio/lunarlight-shared';

import type { Money } from '../statement.ts';

/**
 * The most minor units an amount holds either side of zero: fifteen digits, which a number holds
 * exactly, and more than any statement's balance.
 */
export const MOST_MINOR = 999_999_999_999_999;

/** The currency `code` names in capitals, where it is three ASCII letters. */
export function currency(code: string): string | undefined {
    return /^[A-Za-z]{3}$/.test(code) ? upper(code) : undefined;
}

/** The currencies whose amounts do not have two decimals, as ISO 4217 says, and how many they have. */
const DECIMALS: ReadonlyMap<string, number> = new Map([
    ...[
        'BIF',
        'CLP',
        'DJF',
        'GNF',
        'ISK',
        'JPY',
        'KMF',
        'KRW',
        'PYG',
        'RWF',
        'UGX',
        'UYI',
        'VND',
        'VUV',
        'XAF',
        'XOF',
        'XPF',
    ].map((code) => [code, 0] as const),
    ...['BHD', 'IQD', 'JOD', 'KWD', 'LYD', 'OMR', 'TND'].map((code) => [code, 3] as const),
    ...['CLF', 'UYW'].map((code) => [code, 4] as const),
]);

/** How many decimals the amounts of `currency` have, as ISO 4217 says. */
export function exponent(currency: string): number {
    return DECIMALS.get(currency) ?? 2;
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
