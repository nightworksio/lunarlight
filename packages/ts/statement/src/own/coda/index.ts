// Reading CODA, the coded statement of account of Belgian banks, as Febelfin's standard has it in
// its versions 2.6 and 2.7. Every place below is counted from one, as the standard's annex counts it.
//
// A file is records of 128 characters. The first character says what a record is: `0` heads a
// statement, `1` states the account and the old balance, `2` is a movement in up to three parts, `3`
// adds information to a movement, `8` states the new balance, `4` is a free communication and `9`
// is the trailer, which counts the records `1`, `2`, `3` and `8` of its statement and sums the
// amounts of the movements with detail number `0000`. A statement that disagrees with its own
// trailer, or has none, is refused: it was cut or changed on the way.
//
// An entry's `raw` holds `sequence` and `detail`, `statement_sequence`, `globalisation`,
// `structured_type` and `structured_communication`, `r_transaction`, `reason`, `category_purpose`,
// `purpose`, `counterparty_currency`, `information` and `details`.

import type { Money } from '../../statement.ts';
import * as amount from '../amount.ts';
import { type Held, type Told, admit, admitEntries, admitLine } from '../limit.ts';
import * as date from '../date.ts';
import { type Open, entry, note, party, statement } from '../model.ts';
import { currency as named, directed } from '../money.ts';
import {
    badDirection,
    badTotal,
    badCurrency,
    malformed,
    noAccount,
    noDate,
    notThisFormat,
    sure,
} from '../refused.ts';
import { decode, lines, reference, stated, trim } from '../text.ts';
import { type Group, type Movement, entries, last } from './group.ts';

const WIDTH = 128;
const MAIN = '0000';
/** The release of the CODA format this reader reads, which its header names in its last place. */
const RELEASE = '2';

/** Whether `line` heads a CODA file of the version this reader reads. */
export function heads(line: string): boolean {
    return line.startsWith('0') && line.endsWith(RELEASE) && Array.from(line).length === WIDTH;
}

/** A record, a character at a time, and its line. */
class Written {
    readonly characters: readonly string[];
    readonly line: number;

    constructor(characters: readonly string[], line: number) {
        this.characters = characters;
        this.line = line;
    }

    /** The characters from place `from` to place `to`, both counted from one. */
    field(from: number, to: number): string {
        return this.characters.slice(from - 1, to).join('');
    }

    told(from: number, to: number): string | undefined {
        return stated(this.field(from, to));
    }

    /** What is there, where it is a number that is not all zeros. */
    numbered(from: number, to: number): string | undefined {
        const told = this.told(from, to);
        return told !== undefined && /[^0]/.test(told) ? told : undefined;
    }

    figure(from: number, currency: string): Money {
        return sure(amount.thousandths(this.field(from, from + 14), currency), this.line);
    }

    /** The amount at `from`, with its sign in the place before it. */
    amount(from: number, currency: string): Money {
        const sign = this.field(from - 1, from - 1);
        if (sign !== '0' && sign !== '1') {
            throw badDirection(this.line);
        }
        return directed(this.figure(from, currency), sign === '1');
    }

    /** The day at `from`, or nothing where it is zeros. */
    day(from: number, around: number): date.Day | undefined {
        const written = this.field(from, from + 5);
        return written === '000000' ? undefined : sure(date.coda(written, around), this.line);
    }
}

/** The account number and currency of an account zone, as the structure of the account lays it out. */
function account(
    zone: string,
    structure: string,
): [string | undefined, string | undefined] | undefined {
    const glyphs = Array.from(zone);
    const cut = (from: number, to: number) => stated(glyphs.slice(from, to).join(''));
    switch (structure) {
        // A Belgian number of twelve digits, and its currency after a blank.
        case '0':
            return [cut(0, 12), cut(13, 16)];
        // A foreign number, or the IBAN of a foreign account.
        case '1':
        case '3':
            return [cut(0, 34), cut(34, 37)];
        // The IBAN of a Belgian account is thirty-one characters wide.
        case '2':
            return [cut(0, 31), cut(34, 37)];
        default:
            return undefined;
    }
}

/** The counterparty's account and its currency, in the layout of the payment it came from. */
function otherAccount(zone: string): [string | undefined, string | undefined] {
    const glyphs = Array.from(zone);
    // The number runs to the first blank; a split has a first part, the whole where there is none.
    const number = String(zone.split(' ')[0]);
    const cut = (from: number) => stated(glyphs.slice(from, from + 3).join(''));
    const domestic = Array.from(number).length === 12 ? cut(13) : undefined;
    return [stated(number), cut(34) ?? domestic];
}

interface Opened {
    readonly statement: Open;
    readonly structure: string;
    readonly number: string;
    readonly currency: string;
    readonly groups: Group[];
    records: number;
    debit: bigint;
    credit: bigint;
}

function closed(open: Opened): Open {
    const { statement } = open;
    statement.entries = open.groups.flatMap(entries);
    if (statement.opening !== null && statement.closing !== null) {
        statement.period = { from: statement.opening.date, to: statement.closing.date };
    }
    return statement;
}

class Reading {
    headed: { readonly reference: string | undefined } | undefined;
    open: Opened | undefined;
    readonly done: Open[] = [];
    entries = 0;

    readonly limits: Held;
    readonly year: number;

    constructor(limits: Held, year: number) {
        this.limits = limits;
        this.year = year;
    }

    current(line: number): Opened {
        if (this.open === undefined) {
            throw noAccount(line);
        }
        this.open.records++;
        return this.open;
    }

    last(record: Written): Movement {
        const group = this.current(record.line).groups.at(-1);
        const movement = group === undefined ? undefined : last(group);
        if (movement?.numbers === record.field(3, 10)) {
            return movement;
        }
        throw malformed(record.line);
    }

    header(record: Written): void {
        if (
            this.headed !== undefined ||
            this.open !== undefined ||
            record.characters.at(-1) !== RELEASE
        ) {
            throw malformed(record.line);
        }
        this.headed = { reference: record.told(25, 34) };
    }

    oldBalance(record: Written): void {
        const { line } = record;
        const header = this.headed;
        if (header === undefined) {
            throw malformed(line);
        }
        this.headed = undefined;
        const structure = record.field(2, 2);
        const read = account(record.field(6, 42), structure);
        if (read === undefined) {
            throw malformed(line);
        }
        const [number, code] = read;
        if (number === undefined) {
            throw noAccount(line);
        }
        const currency = code === undefined ? undefined : named(code);
        if (currency === undefined) {
            throw badCurrency(line);
        }
        const amount = record.amount(44, currency);
        const date = record.day(59, this.year);
        if (date === undefined) {
            throw noDate(line);
        }
        const opened = statement();
        opened.account = { number, currency };
        opened.id = header.reference ?? null;
        // The number of the coded statement goes up with every file. A bank that keeps none there
        // may still number its paper statement.
        opened.sequence = record.numbered(126, 128) ?? record.numbered(3, 5) ?? null;
        opened.opening = { amount, date };
        this.open = {
            statement: opened,
            structure,
            number,
            currency,
            groups: [],
            records: 1,
            debit: 0n,
            credit: 0n,
        };
    }

    movement(record: Written): void {
        const { line } = record;
        this.entries++;
        admitEntries(this.limits, this.entries);
        const open = this.current(line);
        const amount = record.amount(33, open.currency);
        const value = record.day(48, this.year);
        const booked = record.day(116, this.year) ?? value;
        if (booked === undefined) {
            throw noDate(line);
        }
        const made = entry(booked, amount);
        const debit = record.field(32, 32) === '1';
        if (debit) {
            made.direction = 'debit';
        }
        made.value_date = value ?? null;
        made.bank_reference = record.told(11, 31) ?? null;
        made.kind = record.told(54, 61) ?? null;
        const [sequence, detail] = [record.field(3, 6), record.field(7, 10)];
        note(made, 'sequence', sequence);
        note(made, 'detail', detail);
        note(made, 'statement_sequence', record.field(122, 124));
        note(made, 'globalisation', record.field(125, 125));
        const movement: Movement = {
            entry: made,
            numbers: record.field(3, 10),
            kind: record.field(54, 54),
            structured: record.field(62, 62) === '1',
            communication: record.field(63, 115),
            information: '',
            details: 0,
        };
        if (detail === MAIN) {
            const moved = BigInt(amount.minor);
            if (debit) {
                open.debit -= moved;
            } else {
                open.credit += moved;
            }
            open.groups.push({ total: movement, parts: [] });
            return;
        }
        // A detail belongs to the record `0000` of its own sequence number, which comes before it.
        const group = open.groups.at(-1);
        if (group?.total.numbers.startsWith(sequence) !== true) {
            throw malformed(line);
        }
        group.parts.push(movement);
    }

    more(record: Written, article: string): void {
        const movement = this.last(record);
        const { entry: made } = movement;
        const known = made.counterparty;
        let [name, number, bic] = [
            known?.name ?? undefined,
            known?.account ?? undefined,
            known?.bic ?? undefined,
        ];
        if (article === '2') {
            movement.communication += record.field(11, 63);
            made.end_to_end_id = reference(record.told(64, 98)) ?? null;
            bic = record.told(99, 109);
            note(made, 'r_transaction', record.field(113, 113));
            note(made, 'reason', record.field(114, 117));
            note(made, 'category_purpose', record.field(118, 121));
            note(made, 'purpose', record.field(122, 125));
        } else {
            const [account, currency] = otherAccount(record.field(11, 47));
            number = account;
            name = record.told(48, 82);
            note(made, 'counterparty_currency', currency ?? '');
            movement.communication += record.field(83, 125);
        }
        made.counterparty = party(name, number, bic);
    }

    information(record: Written, article: string): void {
        let text: string;
        if (article === '1') {
            text = record.field(41, 113);
        } else if (article === '2') {
            text = record.field(11, 115);
        } else {
            text = record.field(11, 100);
        }
        this.last(record).information += text;
    }

    newBalance(record: Written): void {
        const { line } = record;
        const open = this.current(line);
        const named = account(record.field(5, 41), open.structure);
        if (named?.[0] !== open.number) {
            throw malformed(line);
        }
        const amount = record.amount(43, open.currency);
        const date = record.day(58, this.year);
        if (date === undefined) {
            throw noDate(line);
        }
        open.statement.closing = { amount, date };
    }

    trailer(record: Written): void {
        const { line } = record;
        const open = this.open;
        if (open === undefined) {
            throw noAccount(line);
        }
        this.open = undefined;
        const count = record.field(17, 22);
        if (!/^\d+$/.test(count)) {
            throw malformed(line);
        }
        const debit = BigInt(record.figure(23, open.currency).minor);
        const credit = BigInt(record.figure(38, open.currency).minor);
        if (Number(count) !== open.records || debit !== open.debit || credit !== open.credit) {
            throw badTotal(line);
        }
        this.done.push(closed(open));
    }

    read(record: Written): void {
        const [kind, article] = [record.characters[0], record.characters[1]];
        switch (kind) {
            case '0':
                this.header(record);
                return;
            case '1':
                this.oldBalance(record);
                return;
            case '2':
                if (article === '1') {
                    this.movement(record);
                    return;
                }
                if (article === '2' || article === '3') {
                    this.more(record, article);
                    return;
                }
                break;
            case '3':
                if (article === '1' || article === '2' || article === '3') {
                    this.information(record, article);
                    return;
                }
                break;
            case '8':
                this.newBalance(record);
                return;
            case '9':
                this.trailer(record);
                return;
            // A free communication says nothing about a movement, and the trailer does not count it.
            case '4':
                return;
            default:
        }
        throw malformed(record.line);
    }
}

/** Every statement of the CODA file `bytes`. */
export function read(bytes: Uint8Array, { limits, year }: Told): Open[] {
    admit(limits, bytes);
    const reading = new Reading(limits, year);
    let lastLine: number | undefined;
    for (const [index, line] of lines(decode(bytes)).entries()) {
        const number = index + 1;
        admitLine(limits, number, line);
        if (trim(line) === '') {
            continue;
        }
        if (lastLine === undefined && !heads(line)) {
            throw notThisFormat();
        }
        lastLine = number;
        const record = new Written(Array.from(line), number);
        if (record.characters.length !== WIDTH) {
            throw malformed(number);
        }
        reading.read(record);
    }
    if (lastLine === undefined) {
        throw notThisFormat();
    }
    // Every statement ends in its trailer, so one that is still open here was cut short.
    if (reading.headed !== undefined || reading.open !== undefined) {
        throw malformed(lastLine);
    }
    return reading.done;
}
