// Turning one `Ntry` element into the entries it books.
//
// An entry is usually one movement. A batch is one booking of many transactions: the bank books the
// total and lists what it is made of. Where the list adds up to the total each transaction becomes an
// entry of its own, because that is what a ledger matches against. Where it does not, the total is
// booked once and whole, since the account moved by the total whatever the list says.

import {
    type XmlElement as Element,
    xmlChild as child,
    xmlChildren as children,
    xmlOwnText as ownText,
    xmlPath as path,
} from '@nightworksio/lunarlight-shared';

import type { Money } from '../../statement.ts';
import { iso, type Day } from '../date.ts';
import { xml } from '../amount.ts';
import { type Building, copied, entry as building, note, party } from '../model.ts';
import { currency, directed } from '../money.ts';
import { badCurrency, badDirection, malformed, noDate, sure } from '../refused.ts';
import { collapse, lineOf, reference, stated as said, trim } from '../text.ts';

/** The statuses of an entry that is not on the account yet: pending, and for information only. */
const NOT_BOOKED: ReadonlySet<string> = new Set(['PDNG', 'INFO']);

/**
 * The text of the element `names` lead to from `element`, or nothing when there is no such element
 * or it holds nothing but white space.
 */
export function stated(element: Element, names: readonly string[]): string | undefined {
    const found = path(element, names);
    return found === undefined ? undefined : said(ownText(found));
}

/** What every entry of one message shares. */
export class Context {
    /** The document, for the line an element stands on. */
    readonly text: string;
    /** The message's own identifier, from its group header. */
    readonly message: string | undefined;

    constructor(text: string, message: string | undefined) {
        this.text = text;
        this.message = message;
    }

    /** The line `node` opens on. */
    line(node: Element): number {
        return lineOf(this.text, node.start);
    }

    /** The amount an `Amt` element states, unsigned: its text in the currency of its `Ccy`. */
    money(amount: Element): Money {
        const line = this.line(amount);
        const named = amount.attributes.find((attribute) => attribute.local === 'Ccy');
        const code = named === undefined ? undefined : currency(named.value);
        if (code === undefined) {
            throw badCurrency(line);
        }
        return sure(xml(ownText(amount), code), line);
    }

    /** Whether a `CdtDbtInd` element says money left the account. */
    debit(indicator: Element): boolean {
        switch (trim(ownText(indicator))) {
            case 'CRDT':
                return false;
            case 'DBIT':
                return true;
            default:
                throw badDirection(this.line(indicator));
        }
    }

    /** The day a date element states, in its `Dt` or its `DtTm`. */
    day(holder: Element | undefined): Day | undefined {
        if (holder === undefined) {
            return undefined;
        }
        const written = stated(holder, ['Dt']) ?? stated(holder, ['DtTm']);
        return written === undefined ? undefined : sure(iso(written), this.line(holder));
    }
}

/** The status of an entry: a bare code, or since version 8 of the message a code inside a `Cd`. */
function status(entry: Element): string | undefined {
    return stated(entry, ['Sts', 'Cd']) ?? stated(entry, ['Sts']);
}

/** The bank transaction code as `DOMAIN/FAMILY/SUBFAMILY`, as far as the file states it. */
function kind(entry: Element): string | undefined {
    const code = child(entry, 'BkTxCd');
    if (code === undefined) {
        return undefined;
    }
    const parts = [
        stated(code, ['Domn', 'Cd']),
        stated(code, ['Domn', 'Fmly', 'Cd']),
        stated(code, ['Domn', 'Fmly', 'SubFmlyCd']),
    ].filter((part) => part !== undefined);
    return parts.length === 0 ? undefined : parts.join('/');
}

/**
 * The other side of a transaction: the debtor of money that came in and the creditor of money that
 * went out, or the ultimate party of that role where the direct one is not named.
 *
 * The party of the other role is the holder of the account, or stands in for the holder, so it is
 * never taken: a transaction that names nobody on the far side has no counterparty.
 */
function counterparty(detail: Element, debit: boolean): ReturnType<typeof party> {
    const role = debit ? 'Cdtr' : 'Dbtr';
    // Since version 8 the party sits one element deeper.
    const name = (named: string): string | undefined =>
        stated(detail, ['RltdPties', named, 'Nm']) ??
        stated(detail, ['RltdPties', named, 'Pty', 'Nm']);
    const account = `${role}Acct`;
    const agent = `${role}Agt`;
    // An account is an IBAN or, for a card scheme or a domestic number, some other identifier.
    // Reading the IBAN alone leaves those without an account.
    return party(
        name(role) ?? name(`Ultmt${role}`),
        stated(detail, ['RltdPties', account, 'Id', 'IBAN']) ??
            stated(detail, ['RltdPties', account, 'Id', 'Othr', 'Id']),
        stated(detail, ['RltdAgts', agent, 'FinInstnId', 'BICFI']) ??
            stated(detail, ['RltdAgts', agent, 'FinInstnId', 'BIC']),
    );
}

/** Adds to `entry` what one `TxDtls` states about it. */
function describe(entry: Building, detail: Element, debit: boolean): void {
    const told = (names: readonly string[]): string => stated(detail, names) ?? '';
    entry.end_to_end_id = reference(stated(detail, ['Refs', 'EndToEndId'])) ?? null;
    entry.bank_reference ??= stated(detail, ['Refs', 'AcctSvcrRef']) ?? null;
    entry.counterparty = counterparty(detail, debit);
    const remittance = child(detail, 'RmtInf');
    const unstructured = remittance === undefined ? [] : children(remittance, 'Ustrd').map(ownText);
    entry.remittance = said(collapse(unstructured.join(' '))) ?? null;
    note(entry, 'instruction_id', told(['Refs', 'InstrId']));
    note(entry, 'transaction_id', told(['Refs', 'TxId']));
    note(entry, 'mandate_id', told(['Refs', 'MndtId']));
    note(entry, 'payment_information_id', told(['Refs', 'PmtInfId']));
    note(entry, 'structured_reference', told(['RmtInf', 'Strd', 'CdtrRefInf', 'Ref']));
    note(entry, 'additional_remittance_info', told(['RmtInf', 'Strd', 'AddtlRmtInf']));
    note(entry, 'additional_transaction_info', told(['AddtlTxInf']));
}

/** One transaction of a batch: what the account moved by for it, and which way. */
interface Share {
    readonly detail: Element;
    readonly booked: Money;
    readonly debit: boolean;
}

/**
 * What each transaction of a batch moved the account by, or nothing when one of them does not say,
 * or says it in another currency than the entry's.
 */
function shares(
    details: readonly Element[],
    whole: Money,
    debit: boolean,
    context: Context,
): Share[] | undefined {
    const found: Share[] = [];
    for (const detail of details) {
        const amount = child(detail, 'Amt') ?? path(detail, ['AmtDtls', 'TxAmt', 'Amt']);
        if (amount === undefined) {
            return undefined;
        }
        const indicator = child(detail, 'CdtDbtInd');
        const way = indicator === undefined ? debit : context.debit(indicator);
        const booked = directed(context.money(amount), way);
        if (booked.currency !== whole.currency) {
            return undefined;
        }
        found.push({ detail, booked, debit: way });
    }
    return found;
}

/** The entries of a batch whose transactions add up to its total. */
function split(base: Building, found: readonly Share[], context: Context): Building[] {
    return found.map((share) => {
        const entry = copied(base);
        entry.amount = share.booked;
        entry.direction = share.debit ? 'debit' : 'credit';
        // The amount the payer instructed is what the transaction was for. Where the file states
        // it, what the account moved by is stated beside it.
        const instructed = path(share.detail, ['AmtDtls', 'InstdAmt', 'Amt']);
        if (instructed !== undefined) {
            entry.amount = directed(context.money(instructed), share.debit);
            entry.settled = share.booked;
        }
        describe(entry, share.detail, share.debit);
        return entry;
    });
}

/**
 * The entries one `Ntry` books, or nothing for an entry that is not on the account yet.
 *
 * It refuses with the error of the first amount, currency, direction or date that cannot be read,
 * `malformed` for an entry without an amount and `no_date` for one without a day.
 */
export function read(node: Element, context: Context): Building[] | undefined {
    const stage = status(node);
    if (stage !== undefined && NOT_BOOKED.has(stage)) {
        return undefined;
    }
    const line = context.line(node);
    const amount = child(node, 'Amt');
    if (amount === undefined) {
        throw malformed(line);
    }
    const indicator = child(node, 'CdtDbtInd');
    if (indicator === undefined) {
        throw badDirection(line);
    }
    const debit = context.debit(indicator);
    const whole = directed(context.money(amount), debit);
    const value = context.day(child(node, 'ValDt'));
    const booked = context.day(child(node, 'BookgDt')) ?? value;
    if (booked === undefined) {
        throw noDate(line);
    }
    const base = building(booked, whole);
    base.direction = debit ? 'debit' : 'credit';
    base.value_date = value ?? null;
    base.bank_reference = stated(node, ['AcctSvcrRef']) ?? null;
    base.kind = kind(node) ?? stated(node, ['BkTxCd', 'Prtry', 'Cd']) ?? null;
    const told = (names: readonly string[]): string => stated(node, names) ?? '';
    note(base, 'message_id', context.message ?? '');
    note(base, 'status', stage ?? '');
    note(base, 'entry_reference', told(['NtryRef']));
    note(base, 'reversal', told(['RvslInd']));
    note(base, 'proprietary_code', told(['BkTxCd', 'Prtry', 'Cd']));
    note(base, 'additional_entry_info', told(['AddtlNtryInf']));
    note(base, 'batch_message_id', told(['NtryDtls', 'Btch', 'MsgId']));
    note(base, 'batch_payment_id', told(['NtryDtls', 'Btch', 'PmtInfId']));

    const details = children(node, 'NtryDtls').flatMap((group) => children(group, 'TxDtls'));
    const [only] = details;
    if (details.length === 1 && only !== undefined) {
        describe(base, only, debit);
    }
    if (details.length < 2) {
        return [base];
    }
    const found = shares(details, whole, debit, context);
    const sum = found?.reduce((total, share) => total + BigInt(share.booked.minor), 0n);
    if (found !== undefined && sum === BigInt(whole.minor)) {
        return split(base, found, context);
    }
    note(base, 'transactions', String(details.length));
    return [base];
}
