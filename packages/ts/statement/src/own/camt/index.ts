// Reading the ISO 20022 cash management messages: CAMT.053, the statement of a day, CAMT.052, the
// report during it, and CAMT.054, the notification of single bookings.
//
// The three differ in what they are for and hardly in how they are written: each holds a group
// header and then statements (`Stmt`), reports (`Rpt`) or notifications (`Ntfctn`) of an account,
// with its balances and its entries. One reader takes all three and every version of them, and
// answers one statement per `Stmt`, `Rpt` or `Ntfctn`.
//
// The document is read as a stream, and only one element of it at a time is held as a tree: an
// entry, a balance or the account, each of which is small and bounded by the limits. The text has
// to be UTF-8, which is what banks write.

import {
    textOf,
    thrownAs,
    type XmlElement as Element,
    xmlChild as child,
    xmlOwnText as ownText,
    XmlReader as Reader,
    XmlRefusal as Refusal,
    append,
} from '@nightworksio/lunarlight-shared';

import type { Account, Balance } from '../../statement.ts';
import { admit, admitEntries, type Held, type Told } from '../limit.ts';
import { iso } from '../date.ts';
import { currency, directed } from '../money.ts';
import { type Open, statement } from '../model.ts';
import {
    badCurrency,
    badDirection,
    dtd,
    entity,
    fieldTooLong,
    malformed,
    noDate,
    notText,
    notThisFormat,
    sure,
    tooDeep,
} from '../refused.ts';
import { bytesOf, lineOf, stated as said, trim, trimStart, withoutBom } from '../text.ts';
import { Context, read as entries, stated } from './entry.ts';

/** The element each kind of message is in, under `Document`. */
const MESSAGES: ReadonlySet<string> = new Set([
    'BkToCstmrStmt',
    'BkToCstmrAcctRpt',
    'BkToCstmrDbtCdtNtfctn',
]);

/** The element that holds one account's statement, report or notification. */
const STATEMENTS: ReadonlySet<string> = new Set(['Stmt', 'Rpt', 'Ntfctn']);

/** The codes of a balance that opens a statement: the opening booked balance, and the closing balance of the statement before. */
const OPENING: ReadonlySet<string | undefined> = new Set(['OPBD', 'PRCD']);

/** The code of the closing booked balance. */
const CLOSING = 'CLBD';

/**
 * The refusal of a document, in the words of this package. A document with no element at all is no
 * message of any kind, which is what a file with only a declaration in it is.
 */
function refused(refusal: Refusal, text: string, depth: number): Error {
    const line = lineOf(text, refusal.at);
    switch (refusal.kind) {
        case 'doctype':
            return dtd(line);
        case 'entity':
            return entity(line);
        case 'too_deep':
            return tooDeep(depth);
        case 'no_root':
            return notThisFormat();
        case 'malformed':
            return malformed(line);
    }
}

/**
 * Refuses `element` when it, or an element within it, holds more text directly than the field
 * limit.
 *
 * The limit is on what one element of a tree holds. The elements that are read as a stream, the
 * document and a statement among them, hold little but the space between their children, and a
 * statement with thousands of entries holds a lot of that.
 */
function held(element: Element, text: string, limit: number): void {
    const walking = [element];
    for (let next = walking.pop(); next !== undefined; next = walking.pop()) {
        let holds = 0;
        for (const node of next.content) {
            if ('local' in node) {
                walking.push(node);
                continue;
            }
            holds += bytesOf(node.said);
            if (holds > limit) {
                throw fieldTooLong(lineOf(text, node.start), limit);
            }
        }
    }
}

/** One statement being put together. */
interface Being {
    readonly open: Open;
    notBooked: number;
}

/** A document being read into its statements. */
class Reading {
    message: string | undefined;
    entries = 0;
    readonly done: Open[] = [];

    readonly limits: Held;
    readonly text: string;
    readonly source: Reader;

    constructor(limits: Held, text: string, source: Reader) {
        this.limits = limits;
        this.text = text;
        this.source = source;
    }

    context(): Context {
        return new Context(this.text, this.message);
    }

    /** The account a statement is of: its IBAN, or the other identifier an account without one has. */
    account(node: Element): Account | null {
        const number = stated(node, ['Id', 'IBAN']) ?? stated(node, ['Id', 'Othr', 'Id']);
        const written = child(node, 'Ccy');
        let code: string | null = null;
        if (written !== undefined) {
            const named = currency(trim(ownText(written)));
            if (named === undefined) {
                throw badCurrency(this.context().line(written));
            }
            code = named;
        }
        return number === undefined ? null : { number, currency: code };
    }

    /** A `Bal` element: its code and the balance it states. */
    balance(node: Element): [code: string | undefined, balance: Balance] {
        const context = this.context();
        const line = context.line(node);
        const amount = child(node, 'Amt');
        if (amount === undefined) {
            throw malformed(line);
        }
        const indicator = child(node, 'CdtDbtInd');
        if (indicator === undefined) {
            throw badDirection(line);
        }
        const money = directed(context.money(amount), context.debit(indicator));
        const date = context.day(child(node, 'Dt'));
        if (date === undefined) {
            throw noDate(line);
        }
        return [stated(node, ['Tp', 'CdOrPrtry', 'Cd']), { amount: money, date }];
    }

    /** The period a statement says it covers. */
    period(node: Element): Open['period'] {
        const line = this.context().line(node);
        const day = (name: string): string | undefined => {
            const written = stated(node, [name]);
            return written === undefined ? undefined : sure(iso(written), line);
        };
        const from = day('FrDtTm');
        const to = day('ToDtTm');
        return from === undefined || to === undefined ? null : { from, to };
    }

    /** The next event of the document, refused in the words of this package. */
    next(): ReturnType<Reader['read']> {
        try {
            return this.source.read();
        } catch (error) {
            throw this.#refused(error);
        }
    }

    /** The rest of the element `node` opened, read into a tree, held to the field limit. */
    tree(node: Element): Element {
        let tree: Element;
        try {
            tree = this.source.complete(node);
        } catch (error) {
            throw this.#refused(error);
        }
        held(tree, this.text, this.limits.field);
        return tree;
    }

    #refused(error: unknown): unknown {
        // The XML reader refuses with a `Refusal`, and nothing else.
        return refused(thrownAs(error, Refusal), this.text, this.limits.depth);
    }

    /** Adds to `being` what one element directly inside a statement says. */
    state(being: Being, node: Element): void {
        const { open } = being;
        switch (node.local) {
            case 'Id':
                open.id = said(ownText(node)) ?? null;
                break;
            // The electronic sequence number is the one a bank counts without gaps. The legal one
            // is the number on paper.
            case 'ElctrncSeqNb':
                open.sequence = said(ownText(node)) ?? null;
                break;
            case 'LglSeqNb':
                open.sequence ??= said(ownText(node)) ?? null;
                break;
            case 'FrToDt':
                open.period = this.period(node);
                break;
            case 'Acct':
                open.account = this.account(node);
                break;
            case 'Bal': {
                const [code, balance] = this.balance(node);
                if (OPENING.has(code)) {
                    open.opening ??= balance;
                }
                if (code === CLOSING) {
                    open.closing ??= balance;
                }
                break;
            }
            case 'Ntry': {
                this.entries++;
                admitEntries(this.limits, this.entries);
                const booked = entries(node, this.context());
                if (booked === undefined) {
                    being.notBooked++;
                } else {
                    append(open.entries, booked);
                }
                break;
            }
            // A message carries more than a ledger needs, and a later version may add to it.
            default:
        }
    }

    /** Reads the statement whose element just opened, to where it closes. */
    statement(): void {
        const being: Being = { open: statement(), notBooked: 0 };
        // The reader refuses a document that ends inside an element, so the statement ends where
        // its element closes.
        for (let event = this.next(); !('end' in event); event = this.next()) {
            if ('start' in event) {
                this.state(being, this.tree(event.start));
            }
        }
        if (being.notBooked > 0) {
            being.open.remarks.push({ not_booked: { count: being.notBooked } });
        }
        this.done.push(being.open);
    }
}

/**
 * How many of `Document` and its message element are open once `start` opens, `depth` of them
 * open before it: in the message, a statement is read whole, and its header for the message's id.
 */
function opened(reading: Reading, start: Element, depth: number): number {
    const name = start.local;
    if (depth === 0 && name === 'Document') {
        return 1;
    }
    if (depth === 1 && MESSAGES.has(name)) {
        return 2;
    }
    if (depth < 2) {
        throw notThisFormat();
    }
    if (STATEMENTS.has(name)) {
        reading.statement();
    } else {
        const header = reading.tree(start);
        reading.message ??= stated(header, ['MsgId']);
    }
    return depth;
}

/**
 * Reads a CAMT.052, CAMT.053 or CAMT.054 document into its statements, in the order of the file.
 *
 * It refuses with `not_text` when the bytes are not UTF-8, `not_this_format` when they are not XML or
 * the document is not one of the three messages, `dtd` and `entity` for a document type and for a
 * reference to anything one would declare, the error of a limit when the file passes one, and
 * otherwise the error of the element that could not be read, with its line.
 */
export function read(bytes: Uint8Array, { limits }: Told): Open[] {
    admit(limits, bytes);
    const decoded = textOf(bytes);
    if (decoded === undefined) {
        throw notText();
    }
    const text = withoutBom(decoded);
    if (!trimStart(text).startsWith('<')) {
        throw notThisFormat();
    }
    // A statement is written by any bank's own software, so the reader is lenient.
    const reading = new Reading(limits, text, new Reader(text, limits.depth, true));
    // How many of `Document` and its message element are open.
    let depth = 0;
    let found = false;
    for (let event = reading.next(); !('eof' in event); event = reading.next()) {
        // Every element within a message is read whole, so an end closes the message or the
        // document, each of which opened a depth.
        if ('end' in event) {
            depth -= 1;
        } else if ('start' in event) {
            depth = opened(reading, event.start, depth);
            // Only the message element opens a depth of two.
            found ||= depth === 2;
        }
    }
    if (!found) {
        throw notThisFormat();
    }
    return reading.done;
}
