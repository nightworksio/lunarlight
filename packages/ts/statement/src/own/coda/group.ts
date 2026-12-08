// A movement of a CODA statement and the records that are parts of it.

import { type Building, note } from '../model.ts';
import { collapse, digits, splitAtBytes, stated, trimEnd } from '../text.ts';

/** The structured communications that are the Belgian payment reference. */
const PAYMENT_REFERENCE: ReadonlySet<string> = new Set(['101', '102']);

/** The structured communication that is the creditor reference of ISO 11649. */
const CREDITOR_REFERENCE = '100';

/** A record of a movement, with what the records after it add. */
export interface Movement {
    readonly entry: Building;
    /** Its sequence number and its detail number, which the records after it repeat. */
    readonly numbers: string;
    /** The first digit of its transaction code, which says what kind of part it is. */
    readonly kind: string;
    readonly structured: boolean;
    communication: string;
    information: string;
    /** How many records after it are parts of it. */
    details: number;
}

function booked(movement: Movement): Building {
    const { entry } = movement;
    const communication = trimEnd(movement.communication);
    if (movement.structured) {
        const [kind, rest] = splitAtBytes(communication, 3) ?? [communication, ''];
        const twelve = Array.from(rest).slice(0, 12).join('');
        if (PAYMENT_REFERENCE.has(kind) && twelve.length === 12 && digits(twelve)) {
            entry.remittance = `+++${twelve.slice(0, 3)}/${twelve.slice(3, 7)}/${twelve.slice(7)}+++`;
        }
        if (kind === CREDITOR_REFERENCE && rest.startsWith('RF')) {
            // The communication ends in no space, and this one starts with `RF`.
            entry.remittance = rest;
        }
        note(entry, 'structured_type', kind);
        note(entry, 'structured_communication', rest);
    } else {
        entry.remittance = stated(collapse(communication)) ?? null;
    }
    note(entry, 'information', collapse(movement.information));
    if (movement.details > 0) {
        note(entry, 'details', String(movement.details));
    }
    return entry;
}

/** A record with detail number `0000`, and the records after it that are parts of it. */
export interface Group {
    readonly total: Movement;
    readonly parts: Movement[];
}

/** The movement the next record about a movement adds to: the last part, or the total. */
export function last(group: Group): Movement {
    return group.parts.at(-1) ?? group.total;
}

/**
 * The entries of `group`: the transactions a total gathers where they add up to it, each a payment
 * of its own, and otherwise the total, once and whole.
 */
export function entries(group: Group): Building[] {
    const made = transactions(group.total.kind, group.parts);
    const whole = BigInt(group.total.entry.amount.minor);
    const sum = made?.reduce((total, part) => total + BigInt(part.entry.amount.minor), 0n);
    if (made !== undefined && sum === whole) {
        return made.map(booked);
    }
    group.total.details = group.parts.length;
    return [booked(group.total)];
}

/** The kinds of the transactions a total gathers, by the total's kind. */
const GATHERED: ReadonlyMap<string, readonly string[]> = new Map([
    ['1', ['5']],
    ['2', ['6', '7']],
]);

/** The transactions a total of `total`'s kind gathers out of `parts`, where it gathers any. */
function transactions(total: string, parts: readonly Movement[]): Movement[] | undefined {
    const own = GATHERED.get(total);
    // A total with nothing after it gathers nothing that could be booked in its place.
    if (own === undefined || parts.length === 0) {
        return undefined;
    }
    const made: Movement[] = [];
    for (const part of parts) {
        if (own.includes(part.kind)) {
            made.push(part);
            continue;
        }
        const detailed = made.at(-1);
        if (detailed === undefined || part.kind !== '9' || detailed.kind !== '7') {
            return undefined;
        }
        detailed.details++;
    }
    return made;
}
