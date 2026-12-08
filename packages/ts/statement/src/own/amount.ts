// Reading an amount out of the notation a format writes it in.
//
// Every format has its own: a period or a comma for the decimal, digits grouped or not, a sign in
// front or a column beside it. Each reader names the one notation its format uses and nothing else
// is accepted, because a figure read loosely is a figure read wrong: `12,50` taken for period
// notation loses its comma and books a hundred times the money. The digits are counted into minor
// units at the scale of the row's own currency, and a figure too wide is a refusal.

import type { Money } from '../statement.ts';
import { Flaw } from './refused.ts';
import { MOST_MINOR, directed, exponent, money, negated } from './money.ts';
import { digits, trim } from './text.ts';

/**
 * The glyphs a figure carries where a hyphen-minus belongs once it has been through a spreadsheet
 * or a PDF. Dropped as decoration, each would turn a debit into a credit.
 */
const MINUS_GLYPHS: ReadonlySet<string> = new Set(['−', '–', '—', '﹣', '－']);

/** What surrounds a figure without being part of it. */
const DECORATION: ReadonlySet<string> = new Set([' ', '\u00a0', '\u202f', '€', '$', '£', '¥']);

/**
 * `whole` and `fraction` counted into minor units of `currency`. A fraction shorter than the
 * currency's is padded; one longer is refused unless what runs past the scale is zeros.
 */
function count(negative: boolean, whole: string, fraction: string, currency: string): Money | Flaw {
    const scale = exponent(currency);
    const [kept, excess] = [fraction.slice(0, scale), fraction.slice(scale)];
    if (whole === '' || !digits(whole) || !digits(kept) || !/^0*$/.test(excess)) {
        return Flaw.AMOUNT;
    }
    let minor = 0;
    for (const digit of whole + kept.padEnd(scale, '0')) {
        minor = minor * 10 + Number(digit);
        // Past the most, it only grows, so it is refused before it is no longer exact.
        if (minor > MOST_MINOR) {
            return Flaw.OUT_OF_RANGE;
        }
    }
    return directed({ minor, currency }, negative);
}

/** A leading `+` or `-` taken off `raw`, and whether it was the minus. */
function signed(raw: string): [boolean, string] {
    if (raw.startsWith('-')) {
        return [true, raw.slice(1)];
    }
    return [false, raw.startsWith('+') ? raw.slice(1) : raw];
}

/**
 * `whole` without its group marks, where it is digits grouped in threes by `mark`: one to three
 * digits, then at least one group of exactly three.
 */
function ungrouped(whole: string, mark: string): string | undefined {
    const [first = '', ...groups] = whole.split(mark);
    if (first.length < 1 || first.length > 3 || groups.length === 0) {
        return undefined;
    }
    if (groups.some((group) => group.length !== 3)) {
        return undefined;
    }
    const joined = first + groups.join('');
    return digits(joined) ? joined : undefined;
}

/** The part of `text` before the first `mark` and after it, or nothing where there is none. */
function cut(text: string, mark: string): [string, string] | undefined {
    const at = text.indexOf(mark);
    return at < 0 ? undefined : [text.slice(0, at), text.slice(at + mark.length)];
}

/**
 * An unsigned figure with exactly as many digits after `point` as the currency has decimals, and no
 * point at all for a currency without any.
 */
function fixed(negative: boolean, unsigned: string, point: string, currency: string): Money | Flaw {
    const scale = exponent(currency);
    const parts = cut(unsigned, point);
    if (parts?.[1].length === scale && parts[1] !== '') {
        return count(negative, parts[0], parts[1], currency);
    }
    if (parts === undefined && scale === 0) {
        return count(negative, unsigned, '', currency);
    }
    return Flaw.AMOUNT;
}

/** The strict notation of a machine-written export: an optional sign, and `point` exactly. */
export function exact(raw: string, point: string, currency: string): Money | Flaw {
    const [negative, unsigned] = signed(trim(raw));
    return fixed(negative, unsigned, point, currency);
}

/**
 * The notation of a PayPal export: {@link exact} with a comma, and the period that groups thousands
 * in the locale PayPal renders, taken out only of a figure that groups in threes.
 */
export function grouped(raw: string, currency: string): Money | Flaw {
    const [negative, unsigned] = signed(trim(raw));
    const parts = cut(unsigned, ',');
    const whole = ungrouped(parts?.[0] ?? unsigned, '.');
    if (whole === undefined) {
        return fixed(negative, unsigned, ',', currency);
    }
    return fixed(negative, parts === undefined ? whole : `${whole},${parts[1]}`, ',', currency);
}

/** The SWIFT amount of an MT940 field: unsigned, a comma, and up to the currency's decimals. */
export function swift(raw: string, currency: string): Money | Flaw {
    const trimmed = trim(raw);
    const [whole, fraction] = cut(trimmed, ',') ?? [trimmed, ''];
    if (fraction.length > exponent(currency)) {
        return Flaw.AMOUNT;
    }
    return count(false, whole, fraction, currency);
}

/** The decimal of an ISO 20022 amount: unsigned, a period, and past the scale only zeros. */
export function xml(raw: string, currency: string): Money | Flaw {
    const trimmed = trim(raw);
    const [whole, fraction] = cut(trimmed, '.') ?? [trimmed, ''];
    return count(false, whole, fraction, currency);
}

/** The fifteen digits of a CODA amount: twelve whole and three decimals, whatever the currency. */
export function thousandths(raw: string, currency: string): Money | Flaw {
    if (raw.length !== 15) {
        return Flaw.AMOUNT;
    }
    return count(false, raw.slice(0, 12), raw.slice(12), currency);
}

/**
 * The notation of a CSV a person may have opened on the way: `decimal` is the profile's own
 * separator, and the other of `.` and `,` may group the whole digits in threes. Around the figure it
 * takes what a spreadsheet adds: brackets for a negative, a typographic minus, a currency glyph and
 * the spaces of a locale. A fraction longer than the currency's is rounded half up.
 */
export function loose(cell: string, decimal: string, currency: string): Money | Flaw {
    const trimmed = trim(cell);
    const bracketed = trimmed.length >= 2 && trimmed.startsWith('(') && trimmed.endsWith(')');
    const inner = bracketed ? trimmed.slice(1, -1) : trimmed;
    let plain = '';
    for (const glyph of inner) {
        if (!DECORATION.has(glyph)) {
            plain += MINUS_GLYPHS.has(glyph) ? '-' : glyph;
        }
    }
    const [minus, unsigned] = signed(plain);
    const parts = cut(unsigned, decimal);
    if (parts?.[1] === '') {
        return Flaw.AMOUNT;
    }
    const [written, fraction] = parts ?? [unsigned, ''];
    const whole = ungrouped(written, decimal === ',' ? '.' : ',') ?? written;
    if (!digits(fraction)) {
        return Flaw.AMOUNT;
    }
    const scale = exponent(currency);
    const floor = count(false, whole, fraction.slice(0, scale), currency);
    if (floor instanceof Flaw) {
        return floor;
    }
    const guard = fraction.charAt(scale);
    const rounded = guard >= '5' ? money(floor.minor + 1, currency) : floor;
    if (rounded === undefined) {
        return Flaw.OUT_OF_RANGE;
    }
    return bracketed || minus ? negated(rounded) : rounded;
}
