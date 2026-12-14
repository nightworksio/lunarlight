// Reading MT940, the SWIFT customer statement message.
//
// A file is a run of tagged fields. `:20:` opens a statement, `:25:` names its account, `:60F:`
// states the opening balance and its currency, each `:61:` is an entry with its narrative in the
// `:86:` that follows, and `:62F:` closes the statement on its final balance. A statement too long
// for one message continues on the next: that page repeats `:20:` and `:25:`, reopens on `:60M:`
// and the page before it ends on `:62M:`.
//
// An entry's `raw` holds `status`, `customer_reference`, `supplementary`, `narrative` (field 86 as
// written), `gvc` (its business transaction code), and each SEPA keyword or code word of field 86
// under its own name.

import type { Balance } from '../../statement.ts';
import * as amount from '../amount.ts';
import { type Held, type Told, admit, admitEntries } from '../limit.ts';
import * as date from '../date.ts';
import { type Building, type Open, entry, note, party, statement } from '../model.ts';
import { currency, negated } from '../money.ts';
import { Flaw, malformed, noAccount, noCurrency, notThisFormat, ok } from '../refused.ts';
import { decode, reference, stated, trim } from '../text.ts';
import { type Field, fields } from './lexer.ts';
import { type Line, SHAPE, parse } from './line.ts';
import { type Narrative, NONE, keyword, parse as told } from './narrative.ts';

/** The balance field 60 or 62 writes: `C` or `D`, `YYMMDD`, the currency and the amount. */
function balance(content: string, around: number): Balance | undefined {
    const written = trim(content);
    const sign = written.slice(0, 1);
    const day = written.slice(1, 7);
    const code = written.slice(7, 10);
    // Three capitals name a currency as they are written, and no other three characters do: a
    // field too short for them has fewer.
    if ((sign !== 'C' && sign !== 'D') || currency(code) !== code) {
        return undefined;
    }
    const read = ok(amount.swift(written.slice(10), code));
    const on = ok(date.swift(day, around));
    if (read === undefined || on === undefined) {
        return undefined;
    }
    return { amount: sign === 'D' ? negated(read) : read, date: on };
}

/** A statement under way. */
interface Opened {
    readonly statement: Open;
    currency: string | undefined;
    closed: boolean;
    closingUnreadable: boolean;
}

function finished({ statement, closingUnreadable }: Opened): Open {
    if (closingUnreadable) {
        statement.remarks.push('closing_unreadable');
    }
    if (statement.opening !== null && statement.closing !== null) {
        statement.period = { from: statement.opening.date, to: statement.closing.date };
    }
    return statement;
}

class Reading {
    readonly done: Open[] = [];
    open: Opened | undefined;
    id: string | undefined;
    pending: Line | undefined;
    entries = 0;

    readonly limits: Held;
    readonly year: number;

    constructor(limits: Held, year: number) {
        this.limits = limits;
        this.year = year;
    }

    close(): void {
        if (this.open !== undefined) {
            this.done.push(finished(this.open));
        }
        this.open = undefined;
    }

    begin(): Opened {
        this.close();
        const opened = {
            statement: statement(),
            currency: undefined,
            closed: false,
            closingUnreadable: false,
        };
        opened.statement.id = this.id ?? null;
        this.open = opened;
        return opened;
    }

    current(): Opened {
        return this.open !== undefined && !this.open.closed ? this.open : this.begin();
    }

    identify(content: string): void {
        this.id = stated(content);
        if (this.open === undefined || this.open.closed) {
            this.begin();
        }
    }

    nameAccount(content: string): void {
        const number = trim(content);
        const known = this.current().statement.account;
        const open = known !== null && known.number !== number ? this.begin() : this.current();
        open.statement.account = { number, currency: null };
    }

    openOn(content: string, firstPage: boolean): void {
        const read = balance(content, this.year);
        const open = this.current();
        if (read !== undefined) {
            open.currency = read.amount.currency;
            open.statement.opening ??= read;
        } else if (firstPage) {
            open.currency = undefined;
        }
    }

    closeOn(content: string, lastPage: boolean): void {
        const read = balance(content, this.year);
        const open = this.current();
        open.statement.closing = read ?? null;
        open.closingUnreadable = read === undefined;
        open.closed = lastPage;
    }

    enter(field: Field): void {
        const { line } = field;
        this.entries++;
        admitEntries(this.limits, this.entries);
        const open = this.current();
        if (open.statement.account === null) {
            throw noAccount(line);
        }
        if (open.currency === undefined) {
            throw noCurrency(line);
        }
        const parsed = parse(field.content, open.currency, this.year);
        if (parsed === SHAPE) {
            throw malformed(line);
        }
        if (parsed instanceof Flaw) {
            throw parsed.at(line);
        }
        this.pending = parsed;
    }

    file(narrative: string | undefined): void {
        const line = this.pending;
        this.pending = undefined;
        if (line === undefined || this.open === undefined) {
            return;
        }
        const read = narrative === undefined ? NONE : told(narrative);
        this.open.statement.entries.push(booked(line, read, narrative));
    }

    read(field: Field): void {
        if (field.tag === '86') {
            this.file(field.content);
            return;
        }
        // Any other field ends the entry before it: a narrative further on belongs to something
        // else.
        this.file(undefined);
        switch (field.tag) {
            case '20':
                this.identify(field.content);
                break;
            case '25':
                this.nameAccount(field.content);
                break;
            case '28C': {
                const known = this.current().statement;
                known.sequence ??= stated(field.content) ?? null;
                break;
            }
            case '60F':
                this.openOn(field.content, true);
                break;
            case '60M':
                this.openOn(field.content, false);
                break;
            case '62M':
                this.closeOn(field.content, false);
                break;
            case '62F':
                this.closeOn(field.content, true);
                break;
            case '61':
                this.enter(field);
                break;
            default:
            // Banks add fields of their own, and a file is not refused for one this reader has no
            // use for.
        }
    }
}

/** The entry of `line` and the narrative `told` of it, which is `narrative` as written. */
function booked(line: Line, told: Narrative, narrative: string | undefined): Building {
    // SWIFT writes the value date first and the entry date second, and an entry belongs to the day
    // the bank booked it. Where the line states no entry date, the two are one.
    const made = entry(line.entry ?? line.value, line.amount);
    made.value_date = line.value;
    made.counterparty = party(told.name, told.account, keyword(told, 'BIC'));
    made.remittance = told.description ?? null;
    const customer = told.coded ? undefined : line.customer;
    made.end_to_end_id = reference(keyword(told, 'EREF')) ?? reference(customer) ?? null;
    made.bank_reference = line.bank ?? null;
    made.kind = line.kind ?? null;
    note(made, 'status', line.status);
    note(made, 'customer_reference', line.customer ?? '');
    note(made, 'supplementary', line.supplementary ?? '');
    note(made, 'narrative', narrative ?? '');
    note(made, 'gvc', told.code ?? '');
    for (const [name, value] of told.keywords) {
        note(made, name, value);
    }
    return made;
}

/** Every statement of the MT940 file `bytes`. */
export function read(bytes: Uint8Array, { limits, year }: Told): Open[] {
    admit(limits, bytes);
    const found = fields(decode(bytes), limits);
    if (!found.some((field) => field.tag === '20')) {
        throw notThisFormat();
    }
    const reading = new Reading(limits, year);
    for (const field of found) {
        reading.read(field);
    }
    reading.file(undefined);
    reading.close();
    return reading.done;
}
