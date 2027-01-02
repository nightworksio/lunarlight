// Reading the activity export of a PayPal account.
//
// PayPal writes one row per event and several events per payment: the payment itself, a hold placed
// and released around it, and for a payment in another currency two rows that convert the money. A
// ledger wants the payment once, with what it cost the wallet, so the rows are rolled up:
//
// - A hold, an authorisation or a reserve moves nothing in the end, and is counted as not booked.
// - A conversion row belongs to the payment its `Reference Txn ID` names. The leg in the wallet's
//   currency becomes the payment's `settled`, and the payment keeps the amount it was made in.
// - Which currency the wallet holds is only ever what the file shows. A payment the file decides
//   nothing for keeps the amount of its row, and its line is listed as unsettled; so do two payments
//   under one reference that conversion rows name.
// - A conversion row whose payment is not in the file is an entry of its own, counted as orphaned.
// - A fee is an entry of its own, after the payment it was charged for.
// - A payment whose amount or day cannot be read is left out with its conversions, and its line is
//   listed as unreadable.
//
// The export is written in the language of the account, so it is read by a language profile, of
// which Dutch is the one there is. A row of an event the profile does not know refuses the file.
//
// An entry's `raw` holds every cell of the payment's row that holds anything, by its header, and
// `conversion_ids`, the references of the conversion rows folded into it.

import type { Money, Remark } from '../statement.ts';
import * as amount from './amount.ts';
import { type Told, admit, admitEntries } from './limit.ts';
import * as date from './date.ts';
import { type Building, type Open, entry, note, party, statement } from './model.ts';
import { currency as named, directed, money } from './money.ts';
import { notThisFormat, ok, raggedRow, unknownEvent, unsupportedLanguage } from './refused.ts';
import { decode, stated, trim } from './text.ts';
import type { Row } from '@nightworksio/lunarlight-csv';
import { append } from '@nightworksio/lunarlight-shared';

import { rows } from './csv/rows.ts';

const REFERENCE = 'Reference Txn ID';

interface Language {
    readonly signature: readonly string[];
    readonly date: string;
    readonly event: string;
    readonly currency: string;
    readonly gross: string;
    readonly fee: string;
    readonly net: string;
    readonly id: string;
    readonly name: string;
    readonly account: string;
    readonly payments: readonly string[];
    readonly conversions: readonly string[];
    readonly holds: readonly string[];
}

const DUTCH: Language = {
    signature: [
        'Datum',
        'Tijd',
        'Tijdzone',
        'Omschrijving',
        'Valuta',
        'Bruto',
        'Transactiereferentie',
        REFERENCE,
    ],
    date: 'Datum',
    event: 'Omschrijving',
    currency: 'Valuta',
    gross: 'Bruto',
    fee: 'Kosten',
    net: 'Netto',
    id: 'Transactiereferentie',
    name: 'Naam',
    account: 'Bankrekening',
    payments: [
        'Vooraf goedgekeurde betaling – rekening betaald door gebruiker',
        'Express Checkout-betaling',
        'Kosten',
        'Bankstorting naar PP-rekening',
        'Algemene kaartstorting',
        'Bankstorting',
        'General Withdrawal',
        'Transfer to bank',
    ],
    conversions: ['Algemene valutaomrekening'],
    holds: ['Hold', 'Authorization', 'Reserve', 'Reversal of General Account Hold'],
};

const LANGUAGES = [DUTCH];

/** The cells of a row by their headers, in the language of the file. */
class Columns {
    readonly language: Language;
    readonly headers: readonly string[];

    constructor(language: Language, headers: readonly string[]) {
        this.language = language;
        this.headers = headers;
    }

    /** The cell under `header`, where it holds anything: a header the file lacks is at -1, which no row has a cell at. */
    told(row: Row, header: string): string | undefined {
        return stated(row.cell(this.headers.indexOf(header)));
    }

    /** The figure under `header`, nothing where the cell is blank, and `null` where it is no figure. */
    figure(row: Row, header: string): Money | undefined | null {
        const written = this.told(row, header);
        if (written === undefined) {
            return undefined;
        }
        const code = this.told(row, this.language.currency);
        const currency = code === undefined ? undefined : named(code);
        return currency === undefined ? null : (ok(amount.grouped(written, currency)) ?? null);
    }

    gross(row: Row): Money | undefined {
        return this.figure(row, this.language.gross) ?? undefined;
    }
}

interface Line {
    readonly row: Row;
    /** What the row says happened. */
    readonly event: string;
    readonly conversion: boolean;
    readonly id: string | undefined;
    readonly reference: string | undefined;
}

class Rollup {
    readonly unreadable: number[] = [];
    readonly unsettled: number[] = [];
    /** The references of the payments, and how many payments have each. */
    readonly #payments = new Map<string, number>();
    /** Where the first payment of each reference is. */
    readonly #first = new Map<string, number>();
    /** The conversion rows folded into the payment of each reference. */
    readonly #folded = new Map<string, Line[]>();

    readonly columns: Columns;
    readonly lines: readonly Line[];

    constructor(columns: Columns, lines: readonly Line[]) {
        this.columns = columns;
        this.lines = lines;
        for (const [index, line] of lines.entries()) {
            if (!line.conversion && line.id !== undefined) {
                this.#payments.set(line.id, (this.#payments.get(line.id) ?? 0) + 1);
                if (!this.#first.has(line.id)) {
                    this.#first.set(line.id, index);
                }
            }
        }
        for (const line of lines) {
            const parent = this.parent(line);
            if (parent !== undefined) {
                this.#folded.set(parent, [...(this.#folded.get(parent) ?? []), line]);
            }
        }
    }

    /** The reference of the payment a conversion row is folded into, where that is in the file. */
    parent(line: Line): string | undefined {
        const { reference } = line;
        if (!line.conversion || reference === undefined) {
            return undefined;
        }
        return this.#payments.has(reference) && line.id !== reference ? reference : undefined;
    }

    /** Whether more payments than one have the reference conversion rows name. */
    contested(line: Line): boolean {
        if (line.conversion || line.id === undefined) {
            return false;
        }
        return this.#folded.has(line.id) && Number(this.#payments.get(line.id)) > 1;
    }

    /** The conversion rows of the payment at `index`, which only the first under its reference has. */
    conversions(index: number, line: Line): readonly Line[] {
        if (line.conversion || line.id === undefined || this.#first.get(line.id) !== index) {
            return [];
        }
        return this.#folded.get(line.id) ?? [];
    }

    /**
     * The wallet's currency, as the legs of a payment in `native` show it: a leg that restates the
     * payment, and other legs all in one other currency.
     */
    static wallet(native: string, legs: readonly Money[]): string | undefined {
        const restated = legs.some((leg) => leg.currency === native);
        const others = legs.map((leg) => leg.currency).filter((other) => other !== native);
        // Where there is no other leg, `first` is nothing, and so is the wallet.
        const [first] = others;
        return restated && others.every((other) => other === first) ? first : undefined;
    }

    /** The wallet's currency, where every payment of the file that shows one shows the same. */
    fileWallet(): string | undefined {
        const seen: string[] = [];
        for (const [index, line] of this.lines.entries()) {
            const native = this.columns.gross(line.row)?.currency;
            if (native === undefined) {
                continue;
            }
            const legs = this.conversions(index, line).flatMap((leg) => {
                const gross = this.columns.gross(leg.row);
                return gross === undefined ? [] : [gross];
            });
            const wallet = Rollup.wallet(native, legs);
            if (wallet !== undefined) {
                seen.push(wallet);
            }
        }
        const [first] = seen;
        return seen.every((other) => other === first) ? first : undefined;
    }

    /** What was charged beside `gross`: what the net leaves of it, or the fee column. */
    fee(row: Row, gross: Money): Money | undefined | null {
        const { language } = this.columns;
        const net = this.columns.figure(row, language.net);
        if (net !== undefined && net !== null) {
            return money(net.minor - gross.minor, gross.currency) ?? null;
        }
        return this.columns.figure(row, language.fee);
    }

    /** The amounts of `conversions`, and the lines of those whose amount cannot be read. */
    #legs(conversions: readonly Line[]): [Money[], number[]] {
        const legs: Money[] = [];
        const lost: number[] = [];
        for (const leg of conversions) {
            const read = this.columns.gross(leg.row);
            if (read === undefined) {
                lost.push(leg.row.line());
            } else {
                legs.push(read);
            }
        }
        return [legs, lost];
    }

    /** The entries of `line`, the payment at `index`, or nothing where it cannot be read. */
    entries(index: number, line: Line, wallet: string | undefined): Building[] | undefined {
        const { language } = this.columns;
        const told = (header: string) => this.columns.told(line.row, header);
        const written = told(language.date);
        const booked = written === undefined ? undefined : ok(date.slashed(written));
        const gross = this.columns.gross(line.row);
        if (booked === undefined || gross === undefined) {
            return undefined;
        }
        const fee = this.fee(line.row, gross);
        if (fee === null) {
            return undefined;
        }
        const native = gross.currency;
        const conversions = this.conversions(index, line);
        const [legs, lost] = this.#legs(conversions);
        // The payment's own conversion says most, and the rest of the file speaks where it does
        // not. Where neither does, nothing is assumed.
        const held = Rollup.wallet(native, legs) ?? wallet;
        const home = legs.filter((leg) => leg.currency === held);
        const away = legs.filter((leg) => leg.currency !== held);
        // Only a single leg says what one payment came to.
        const single = (legs: readonly Money[]) =>
            legs.length === 1 && legs[0] !== undefined
                ? directed(legs[0], gross.minor < 0)
                : undefined;

        const contested = this.contested(line);
        const made = entry(booked, gross);
        if (contested) {
            // Which of the payments under this reference the conversion belongs to is not in the
            // file.
        } else if (held === native) {
            // The row is the wallet's side of the payment, and the conversion says what it was for.
            const paid = single(away);
            if (paid !== undefined) {
                made.settled = gross;
                made.amount = paid;
            }
        } else if (away.every((leg) => leg.currency === native)) {
            // Beside the leg in the wallet's currency there is at most the one that restates the
            // payment. A leg in a third currency would make this a conversion of something else.
            made.settled = single(home) ?? null;
        }
        const converted = contested || legs.length > 0;
        made.kind = line.event;
        made.bank_reference = line.id ?? null;
        made.counterparty = party(told(language.name), told(language.account), undefined);
        // A row has a cell under each header, as its width was checked.
        for (const [at, header] of this.columns.headers.entries()) {
            note(made, header, String(line.row.cells()[at]));
        }
        const ids = conversions.flatMap((leg) => (leg.id === undefined ? [] : [leg.id]));
        note(made, 'conversion_ids', ids.join(' '));
        const booking = [made];
        if (fee !== undefined && fee.minor !== 0) {
            const charged = entry(booked, fee);
            charged.kind = language.fee;
            charged.bank_reference = made.bank_reference;
            charged.counterparty = made.counterparty;
            booking.push(charged);
        }
        append(this.unreadable, lost);
        if (converted && made.settled === null) {
            this.unsettled.push(line.row.line());
        }
        return booking;
    }

    statement(held: number): Open {
        const read = statement();
        const wallet = this.fileWallet();
        let orphans = 0;
        for (const [index, line] of this.lines.entries()) {
            if (this.parent(line) !== undefined) {
                continue;
            }
            const entries = this.entries(index, line, wallet);
            if (entries === undefined) {
                this.unreadable.push(line.row.line());
            } else {
                orphans += line.conversion ? 1 : 0;
                append(read.entries, entries);
            }
        }
        this.unreadable.sort((one, other) => one - other);
        const remarks: Remark[] = [];
        if (held > 0) {
            remarks.push({ not_booked: { count: held } });
        }
        if (orphans > 0) {
            remarks.push({ orphaned: { count: orphans } });
        }
        if (this.unsettled.length > 0) {
            remarks.push({ unsettled: { lines: this.unsettled } });
        }
        if (this.unreadable.length > 0) {
            remarks.push({ unreadable: { lines: this.unreadable } });
        }
        append(read.remarks, remarks);
        return read;
    }
}

function language(headers: readonly string[]): Language | undefined {
    return LANGUAGES.find((language) => language.signature.every((name) => headers.includes(name)));
}

/** Whether `header` is the header of a PayPal export in a language there is a profile of. */
export function speaks(header: Row): boolean {
    return language(header.cells().map(trim)) !== undefined;
}

/** The one statement of the PayPal export `bytes`. */
export function read(bytes: Uint8Array, { limits }: Told): Open[] {
    admit(limits, bytes);
    const found = rows(decode(bytes), ',', limits).filter((row) => !row.isBlank());
    const [header, ...body] = found;
    if (header === undefined) {
        throw notThisFormat();
    }
    // PayPal pads some headers with a space, and not the same ones in every export.
    const headers = header.cells().map(trim);
    const spoken = language(headers);
    if (spoken === undefined) {
        throw headers.includes(REFERENCE) ? unsupportedLanguage() : notThisFormat();
    }
    const columns = new Columns(spoken, headers);
    const lines: Line[] = [];
    let held = 0;
    for (const [count, row] of body.entries()) {
        admitEntries(limits, count + 1);
        if (row.cells().length !== header.cells().length) {
            throw raggedRow(row.line());
        }
        const event = columns.told(row, spoken.event);
        if (event === undefined) {
            continue;
        }
        if (spoken.holds.includes(event)) {
            held++;
            continue;
        }
        const conversion = spoken.conversions.includes(event);
        if (!conversion && !spoken.payments.includes(event)) {
            throw unknownEvent(row.line());
        }
        lines.push({
            row,
            event,
            conversion,
            id: columns.told(row, spoken.id),
            reference: columns.told(row, REFERENCE),
        });
    }
    return [new Rollup(columns, lines).statement(held)];
}
