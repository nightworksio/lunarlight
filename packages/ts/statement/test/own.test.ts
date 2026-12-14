// The pieces of the package's own reader, each at the edges the vectors do not reach.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

import { describe, expect, test } from 'vitest';

import { repository } from '../../tools/files.ts';
import { type Format, StatementError, read } from '../src/index.ts';
import * as amount from '../src/own/amount.ts';
import * as date from '../src/own/date.ts';
import { detect } from '../src/own/format.ts';
import { coded } from '../src/own/mt940/coded.ts';
import { parse as line } from '../src/own/mt940/line.ts';
import { parse as narrative } from '../src/own/mt940/narrative.ts';
import { Flaw } from '../src/own/refused.ts';
import { reference, splitAtBytes } from '../src/own/text.ts';

const euro = (minor: number) => ({ minor, currency: 'EUR' });

describe('an amount', () => {
    test('is read with a sign in front, grouped or not, in every notation', () => {
        expect(amount.exact('+1.00', '.', 'EUR')).toEqual(euro(100));
        expect(amount.grouped('a.bcd,00', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.grouped('1.234', 'JPY')).toEqual({ minor: 1234, currency: 'JPY' });
        expect(amount.grouped('1234,56', 'EUR')).toEqual(euro(123_456));
        expect(amount.exact('1,00', ',', 'JPY')).toBe(Flaw.AMOUNT);
        expect(amount.exact('1', ',', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.swift('100', 'EUR')).toEqual(euro(10_000));
        expect(amount.thousandths('1', 'EUR')).toBe(Flaw.AMOUNT);
    });

    test('of a spreadsheet takes its brackets, its minus glyphs and its decoration', () => {
        expect(amount.loose('(1.00)', '.', 'EUR')).toEqual(euro(-100));
        expect(amount.loose('(1.00', '.', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.loose('12.00)', '.', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.loose('€ 1.00', '.', 'EUR')).toEqual(euro(100));
        expect(amount.loose('−1.00', '.', 'EUR')).toEqual(euro(-100));
    });
});

describe('a day', () => {
    test('is read in its century and refused where it is not written in full', () => {
        expect(date.century(10, 2090)).toBe(2110);
        expect(date.two('1')).toBe(Flaw.DATE);
        expect(date.iso('2026-1-1')).toBe(Flaw.DATE);
        expect(date.slashed('a/1/2026')).toBe(Flaw.DATE);
    });
});

test('a text shorter than a cut is not cut', () => {
    expect(splitAtBytes('ab', 3)).toBeUndefined();
});

test('a placeholder for no reference is told in any case of ASCII alone', () => {
    expect([reference(' NonRef '), reference('notprovided')]).toEqual([undefined, undefined]);
    // Unicode's capitals would make the dotless `ı` an `I`, and the reference a placeholder.
    expect(reference('notprov\u0131ded')).toBe('notprov\u0131ded');
});

test('a head is judged by its whole lines, and a CSV that cannot be read is none', () => {
    const encode = (text: string) => new TextEncoder().encode(text);
    const lines = `:20:1\n${'x'.repeat(9000)}`;
    expect(detect(encode(lines))).toBe('mt940');
    expect(detect(encode(`:20:1${'x'.repeat(9000)}`))).toBe('mt940');
    expect(detect(encode('"a'))).toBeNull();
});

describe('an MT940 line', () => {
    test('has a type of a capital and three capitals, digits or spaces', () => {
        const read = line('2601150115C10,00N1 Xref', 'EUR', 2026);
        expect(read !== 'shape' && !(read instanceof Flaw) && read.kind).toBe('N1 X');
    });

    test('has a type only where all four of its characters are there', () => {
        const read = (content: string) => {
            const parsed = line(content, 'EUR', 2026);
            return parsed === 'shape' || parsed instanceof Flaw
                ? parsed
                : [parsed.amount, parsed.kind, parsed.customer, parsed.supplementary];
        };
        expect(read('260115C1,00NTR')).toEqual([euro(100), undefined, 'NTR', undefined]);
        expect(read('260115C1,00 ABCref')).toEqual([euro(100), undefined, 'ABCref', undefined]);
        expect(read('260115CR1,00NTRFref//bank\nmore')).toEqual([euro(100), 'NTRF', 'ref', 'more']);
        expect(read('260115C1,00NTRFref//bank\nmore\nyet more')).toBe('shape');
    });

    test('has an amount with or without its comma, and an entry date that is a day', () => {
        const read = line('260115C10NTRFref', 'EUR', 2026);
        expect(read !== 'shape' && !(read instanceof Flaw) && read.amount).toEqual(euro(1000));
        expect(line('2601151340C10,00NTRFref', 'EUR', 2026)).toBe(Flaw.DATE);
    });
});

describe('a narrative', () => {
    test('of code words closed by slashes reads what it has', () => {
        expect(coded('/TRTP/X')).toEqual({
            code: undefined,
            name: undefined,
            account: undefined,
            description: undefined,
            keywords: [['TRTP', 'X']],
            coded: true,
        });
    });

    test('of code words closed by slashes reads a last one left open and a remittance', () => {
        expect(coded('/EREF/E2E')?.keywords).toEqual([['EREF', 'E2E']]);
        const read = coded('/CNTP/NL1/LUNANL2A/Name/City//REMI/USTD//Invoice 12/');
        expect([read?.account, read?.name, read?.description]).toEqual([
            'NL1',
            'Name',
            'Invoice 12',
        ]);
    });

    test('of code words in running text keeps the first of a name', () => {
        expect(coded('/trtp/x /name/a /name/b')?.name).toBe('a');
    });

    test('of SEPA keywords drops one with no value, and reads a BIC only where it has one', () => {
        expect(narrative('166?20EREF++SVWZ+Pay').keywords).toEqual([['SVWZ', 'Pay']]);
        expect(narrative('166?20Text BIC ?30x').keywords).toEqual([]);
        expect(narrative('166?20Text BIC LUNANL2A').description).toBe('Text');
        // What stands before the first `?` is the code, not a subfield its digits would name.
        expect(narrative('201?20Rent').description).toBe('Rent');
        expect(narrative('166?20BIC LUNANL2A+x').keywords).toEqual([['BIC', 'LUNANL2A+x']]);
    });
});

/** The vector file `name` of `vectors/statement/`. */
const vector = (name: string) => readFileSync(join(repository, 'vectors/statement', name), 'utf8');

/** The statements `text` holds, read as `format`. */
const statements = (format: Format, text: string) =>
    read(new TextEncoder().encode(text), { year: 2026, format }).statements;

/** The first statement `text` holds, read as `format`. */
const first = (format: Format, text: string) => {
    const [statement] = statements(format, text);
    if (statement === undefined) {
        throw new Error('the file holds no statement');
    }
    return statement;
};

/** The kind of error reading `text` as `format` is refused with. */
const refusal = (format: Format, text: string) => {
    try {
        statements(format, text);
    } catch (error) {
        return error instanceof StatementError ? error.kind : error;
    }
    return undefined;
};

/** `text` with each of `pairs` replaced, every one of them there to replace. */
const edited = (text: string, ...pairs: (readonly [string, string])[]) =>
    pairs.reduce((done, [from, to]) => {
        expect(done).toContain(from);
        return done.replace(from, to);
    }, text);

describe('an MT940 file', () => {
    test('that names an account before its reference has a statement of no reference', () => {
        const read = first('mt940', ':28C:\n:20:A\n:25:NL1\n');
        expect([read.id, read.sequence, read.account?.number]).toEqual([null, null, 'NL1']);
    });

    test('that names another account begins another statement', () => {
        const read = statements('mt940', ':20:A\n:25:NL1\n:25:NL2\n');
        expect(read.map((one) => one.account?.number)).toEqual(['NL1', 'NL2']);
    });

    test('keeps the currency of its first page past a later opening it cannot read', () => {
        const read = first(
            'mt940',
            ':20:A\n:25:NL1\n:60F:C260601EUR1,00\n:60M:X\n:61:2606020602D1,00NTRFNONREF\n',
        );
        expect(read.entries.map((one) => one.amount)).toEqual([euro(-100)]);
    });
});

describe('an MT940 statement', () => {
    const opened = ':20:A\n:25:NL1\n:60F:C260101EUR0,00\n';
    const entry = ':61:2601020102D1,00NTRFNONREF\n';

    test('is opened by its reference alone, and by one after a statement closed', () => {
        expect(statements('mt940', ':20:A\n').map((one) => [one.id, one.remarks])).toEqual([
            ['A', []],
        ]);
        const read = statements('mt940', `${opened}:62F:C260101EUR0,00\n:20:B\n`);
        expect(read.map((one) => one.id)).toEqual(['A', 'B']);
        expect(refusal('mt940', ':25:NL1\n')).toBe('not_this_format');
    });

    test('is closed by its final balance, and not by one of a page', () => {
        expect(statements('mt940', `${opened}:62F:C260101EUR0,00\n:25:NL1\n`)).toHaveLength(2);
        const paged = first('mt940', `${opened}:62M:C260101EUR1,00\n:60M:C260102EUR2,00\n`);
        expect(paged.closing).toEqual({ amount: euro(100), date: '2026-01-01' });
        expect(paged.remarks).toEqual([]);
    });

    test('reads its currency from a page it opens on, and from no first page it cannot read', () => {
        const page = first('mt940', `:20:A\n:25:NL1\n:60M:C260101EUR1,00\n${entry}`);
        expect([page.opening?.amount, page.entries[0]?.amount]).toEqual([euro(100), euro(-100)]);
        expect(refusal('mt940', `${opened}:60F:X\n${entry}`)).toBe('no_currency');
    });

    test('has a balance of a sign, a day, three capitals and an amount', () => {
        for (const balance of ['X260101EUR1,00', 'C260101Eur1,00', 'C260101EU', 'C2601']) {
            const read = first('mt940', `:20:A\n:25:NL1\n:62F:${balance}\n`);
            expect([read.closing, read.remarks], balance).toEqual([null, ['closing_unreadable']]);
        }
        const read = first('mt940', ':20:A\n:25:NL1\n:62F:D260101EUR1,00\n');
        expect(read.closing).toEqual({ amount: euro(-100), date: '2026-01-01' });
    });
});

describe('a camt.053 statement', () => {
    const camt = vector('camt/statement.xml');
    const bal = '<Amt Ccy="EUR">1000.00</Amt>\n        <CdtDbtInd>CRDT</CdtDbtInd>';
    const last = '<Amt Ccy="EUR">2.55</Amt>\n        <CdtDbtInd>DBIT</CdtDbtInd>';

    test('that opens with a byte order mark is read as the one without', () => {
        expect(statements('camt053', `\uFEFF${camt}`)).toEqual(statements('camt053', camt));
    });

    test('of an account with only a currency is of no account', () => {
        const text = edited(camt, ['<Id><IBAN>NL45LUNA0000000001</IBAN></Id>', '']);
        expect(first('camt053', text).account).toBeNull();
        expect(refusal('camt053', edited(camt, ['<Ccy>EUR</Ccy>', '<Ccy>XX</Ccy>']))).toBe(
            'bad_currency',
        );
    });

    test('refuses a balance without its amount, its direction or its day', () => {
        expect(refusal('camt053', edited(camt, [bal, '<CdtDbtInd>CRDT</CdtDbtInd>']))).toBe(
            'malformed',
        );
        expect(refusal('camt053', edited(camt, [bal, '<Amt Ccy="EUR">1000.00</Amt>']))).toBe(
            'bad_direction',
        );
        const day = '<Dt><Dt>2026-03-31</Dt></Dt>';
        expect(refusal('camt053', edited(camt, [day, '']))).toBe('no_date');
        expect(refusal('camt053', edited(camt, [day, '<Dt></Dt>']))).toBe('no_date');
    });

    test('of a blank reference and a period cut short says neither', () => {
        const read = first(
            'camt053',
            edited(
                camt,
                ['<FrDtTm>2026-04-01T00:00:00+02:00</FrDtTm>', ''],
                ['<Id>STMT-2026-04</Id>', '<Id> </Id>'],
                ['<ElctrncSeqNb>4</ElctrncSeqNb>', '<ElctrncSeqNb> </ElctrncSeqNb>'],
            ),
        );
        expect([read.id, read.sequence, read.period]).toEqual([null, '1', null]);
    });

    test('of a blank legal number and a balance of no code has neither', () => {
        const read = first(
            'camt053',
            edited(
                camt,
                ['<ElctrncSeqNb>4</ElctrncSeqNb>', ''],
                ['<LglSeqNb>1</LglSeqNb>', '<LglSeqNb> </LglSeqNb>'],
                ['<Tp><CdOrPrtry><Cd>CLAV</Cd></CdOrPrtry></Tp>', ''],
            ),
        );
        expect([read.sequence, read.closing?.amount]).toEqual([null, euro(310_000)]);
    });

    test('refuses an entry without its amount or its direction, and reads one of no status', () => {
        expect(refusal('camt053', edited(camt, ['<Amt Ccy="EUR">2.55</Amt>', '']))).toBe(
            'malformed',
        );
        expect(refusal('camt053', edited(camt, [last, '<Amt Ccy="EUR">2.55</Amt>']))).toBe(
            'bad_direction',
        );
        const unstated = edited(camt, [`${last}\n        <Sts>BOOK</Sts>`, last]);
        expect(first('camt053', unstated).entries.at(-1)?.raw).not.toHaveProperty('status');
    });

    test("keeps the references of an entry's one transaction, and the bank's where the entry has none", () => {
        const text = edited(
            camt,
            [
                '<Amt Ccy="EUR">34.95</Amt>',
                '<Amt xml:lang="nl" Ccy="EUR">34.95</Amt>\n        <RvslInd>true</RvslInd>',
            ],
            [
                '<TxDtls>\n            <RltdPties>\n              <Cdtr>',
                '<TxDtls>\n            <Refs><AcctSvcrRef>BANK-3</AcctSvcrRef><InstrId>INSTR-3</InstrId><TxId>TX-3</TxId><PmtInfId>PMT-3</PmtInfId></Refs>\n            <RltdPties>\n              <Cdtr>',
            ],
        );
        const entry = first('camt053', text).entries.find(
            (one) => one.raw['entry_reference'] === '3',
        );
        expect([entry?.amount, entry?.bank_reference]).toEqual([euro(-3495), 'BANK-3']);
        expect(entry?.raw).toMatchObject({
            instruction_id: 'INSTR-3',
            transaction_id: 'TX-3',
            payment_information_id: 'PMT-3',
            reversal: 'true',
        });
    });
});

describe('a CODA file', () => {
    const records = vector('coda/statement.cod')
        .split(/\r?\n/)
        .filter((record) => record !== '');
    /** The file with each edit written over a record at a column counted from one. */
    const coda = (edits: (readonly [number, number, string])[], kept?: number[]) => {
        const written = [...records];
        for (const [record, column, text] of edits) {
            const was = String(written[record - 1]);
            written[record - 1] =
                was.slice(0, column - 1) + text + was.slice(column - 1 + text.length);
        }
        const chosen = kept === undefined ? written : kept.map((at) => String(written[at - 1]));
        return chosen.map((record) => `${record}\r\n`).join('');
    };

    test('keeps a structured communication shorter than its type', () => {
        const read = first('coda', coda([[11, 63, `11${' '.repeat(51)}`]]));
        expect(read.entries.at(-1)?.raw).toMatchObject({ structured_type: '11' });
        expect(read.entries.at(-1)?.raw).not.toHaveProperty('structured_communication');
    });

    test('of no number on either side has no sequence, and has no reference where it is blank', () => {
        const read = first(
            'coda',
            coda([
                [2, 126, '000'],
                [2, 3, '000'],
                [1, 25, ' '.repeat(10)],
            ]),
        );
        expect([read.id, read.sequence]).toEqual([null, null]);
    });

    test('reads an account of the first structure, and refuses one of no structure', () => {
        expect(first('coda', coda([[2, 2, '1']])).account).toEqual({
            number: 'BE49999000000171',
            currency: 'EUR',
        });
        expect(refusal('coda', coda([[2, 2, '9']]))).toBe('malformed');
    });

    test('reads a counterparty whose account has no blank after it', () => {
        const read = first('coda', coda([[5, 11, 'X'.repeat(37)]]));
        expect(read.entries[0]?.counterparty?.account).toBe('X'.repeat(37));
    });

    test('refuses a balance or a movement of no day', () => {
        expect(refusal('coda', coda([[2, 59, '000000']]))).toBe('no_date');
        expect(refusal('coda', coda([[12, 58, '000000']]))).toBe('no_date');
        expect(
            refusal(
                'coda',
                coda([
                    [3, 48, '000000'],
                    [3, 116, '000000'],
                ]),
            ),
        ).toBe('no_date');
    });

    test('reads a movement of no value day, bank reference or kind', () => {
        const read = first(
            'coda',
            coda([
                [3, 11, ' '.repeat(21)],
                [3, 54, ' '.repeat(8)],
                [3, 48, '000000'],
            ]),
        );
        const [entry] = read.entries;
        expect([entry?.value_date, entry?.bank_reference, entry?.kind]).toEqual([null, null, null]);
    });

    test('refuses a trailer of no statement', () => {
        expect(refusal('coda', coda([], [1, 14]))).toBe('no_account');
    });

    test('is headed by a record of 128 characters that starts with 0 and ends in its release', () => {
        const header = String(records[0]);
        for (const wrong of [`${header}2`, `1${header.slice(1)}`, `${header.slice(0, -1)}1`]) {
            expect(refusal('coda', `${wrong}\r\n`), wrong).toBe('not_this_format');
        }
        expect(refusal('coda', coda([], [1]))).toBe('malformed');
    });

    test('refuses a header within a statement, or of another release after one', () => {
        const all = records.map((_, at) => at + 1);
        expect(() => statements('coda', coda([], [1, 2, 1, ...all.slice(2)]))).toThrow(
            'line 3 is not shaped',
        );
        const again = coda([]) + coda([[1, 128, '1']]);
        expect(refusal('coda', again)).toBe('malformed');
        expect(statements('coda', coda([]) + coda([]))).toHaveLength(2);
    });

    test('reads an account of the third structure in all its 34 characters', () => {
        const number = 'A'.repeat(34);
        const read = first(
            'coda',
            coda([
                [2, 2, '3'],
                [2, 6, number],
                [12, 5, number],
            ]),
        );
        expect(read.account).toEqual({ number, currency: 'EUR' });
    });

    test('books a debit of nothing as a debit', () => {
        const read = first(
            'coda',
            coda([
                [11, 32, '1'.padEnd(16, '0')],
                [14, 38, '000000002150000'],
            ]),
        );
        expect([read.entries[3]?.amount, read.entries[3]?.direction]).toEqual([euro(0), 'debit']);
    });

    test("names a counterparty's currency after a Belgian number of twelve digits alone", () => {
        const counterparty = (...edits: (readonly [number, number, string])[]) => {
            const [entry] = first('coda', coda([[5, 45, '   '], ...edits])).entries;
            return [entry?.counterparty?.account, entry?.raw['counterparty_currency']];
        };
        expect(counterparty()).toEqual(['BE38999000000272', undefined]);
        expect(counterparty([5, 11, '999000000373 GBP   '])).toEqual(['999000000373', 'GBP']);
        expect(counterparty([5, 11, ' 999000000373 GBP'])).toEqual([null, undefined]);
        expect(first('coda', coda([[5, 11, '999000000373 GBP   ']])).entries[0]?.raw).toMatchObject(
            {
                counterparty_currency: 'EUR',
            },
        );
    });

    test("keeps the purpose of a movement's second part, and the information of each article", () => {
        const read = first(
            'coda',
            coda([
                [4, 113, '1SEPAOTHRSALA'],
                [6, 2, '2'],
                [6, 11, `${'a'.repeat(90)}b`],
                [6, 115, 'c'],
            ]),
        );
        expect(read.entries[0]?.raw).toMatchObject({
            r_transaction: '1',
            reason: 'SEPA',
            category_purpose: 'OTHR',
            purpose: 'SALA',
            information: `${'a'.repeat(90)}b${' '.repeat(13)}c`.replace(/ +/g, ' '),
        });
        const third = first(
            'coda',
            coda([
                [6, 2, '3'],
                [6, 11, `${'a'.repeat(90)}b`],
            ]),
        );
        expect(third.entries[0]?.raw).toMatchObject({ information: 'a'.repeat(90) });
    });

    test('reads a payment reference of twelve digits, and a creditor reference after its type', () => {
        const remittance = (at: number, ...edits: (readonly [number, number, string])[]) =>
            first('coda', coda(edits)).entries[at]?.remittance;
        const reference = '+++123/4567/89002+++';
        expect(remittance(1)).toBe(reference);
        expect(remittance(1, [7, 63, '102'])).toBe(reference);
        expect(remittance(1, [7, 78, 'X'])).toBe(reference);
        expect(remittance(1, [7, 71, ' '.repeat(7)])).toBeNull();
        expect(remittance(3)).toBe('RF18539007547034');
        expect(remittance(3, [11, 63, '999'])).toBeNull();
        expect(remittance(3, [11, 66, 'XX'])).toBeNull();
    });

    test('books a total of nothing with nothing after it', () => {
        const read = first(
            'coda',
            coda([
                [3, 54, '1'],
                [3, 33, '0'.repeat(15)],
                [14, 23, '000000000034950'],
            ]),
        );
        expect(read.entries.map((entry) => entry.amount.minor)).toEqual([0, 215_000, -3495, 3000]);
    });

    test('books the parts of a total where a 9 details only the 7 before it', () => {
        const costs = vector('coda/costs-broken-down.cod')
            .split(/\r?\n/)
            .filter((record) => record !== '');
        const booked = (...kinds: string[]) => {
            const written = [...costs];
            const edits: [number, number, string][] = [
                [3, 54, '2'],
                [4, 33, '000000000021500'],
                [4, 54, String(kinds[0])],
                [5, 54, String(kinds[1])],
            ];
            for (const [record, column, text] of edits) {
                const was = String(written[record - 1]);
                written[record - 1] =
                    was.slice(0, column - 1) + text + was.slice(column - 1 + text.length);
            }
            const read = first('coda', written.map((record) => `${record}\r\n`).join(''));
            return read.entries.map((entry) => [entry.raw['detail'], entry.raw['details']]);
        };
        expect(booked('7', '9')).toEqual([['0001', '1']]);
        expect(booked('7', '8')).toEqual([['0000', '2']]);
        expect(booked('6', '9')).toEqual([['0000', '2']]);
    });

    test('refuses a trailer whose count is not digits alone', () => {
        expect(refusal('coda', coda([[14, 17, ' 00011']]))).toBe('malformed');
    });
});

describe('a PayPal export', () => {
    const header =
        'Datum,Tijd,Tijdzone,Omschrijving,Valuta,Bruto,Transactiereferentie,Reference Txn ID\n';
    const row = (cells: string) => `5/1/2026,10:00:00,Europe/Berlin,${cells}\n`;

    test('of only the columns it must have, and no reference, reads its payment', () => {
        const [entry] = first(
            'paypal-csv',
            header + row('Express Checkout-betaling,EUR,"-4,00",,'),
        ).entries;
        expect([entry?.amount, entry?.bank_reference, entry?.counterparty]).toEqual([
            euro(-400),
            null,
            null,
        ]);
    });

    test('cannot read a row of no currency or no day', () => {
        const blank = header + row('Express Checkout-betaling,,"-4,00",T1,');
        expect(first('paypal-csv', blank).remarks).toEqual([{ unreadable: { lines: [2] } }]);
        const undated = `${header},10:00:00,Europe/Berlin,Express Checkout-betaling,EUR,"-4,00",T1,\n`;
        expect(first('paypal-csv', undated).remarks).toEqual([{ unreadable: { lines: [2] } }]);
    });

    test('settles a payment by conversions of no reference of their own', () => {
        const text =
            header +
            row('Express Checkout-betaling,USD,"-4,00",T1,') +
            row('Algemene valutaomrekening,USD,"4,00",,T1') +
            row('Algemene valutaomrekening,EUR,"-3,00",,T1');
        const [entry] = first('paypal-csv', text).entries;
        expect(entry?.settled).toEqual(euro(-300));
        expect(entry?.raw).not.toHaveProperty('conversion_ids');
    });

    test('that is empty is not one', () => {
        expect(refusal('paypal-csv', '')).toBe('not_this_format');
    });

    test('reads every payment it knows, and counts a reserve as not booked', () => {
        const events = [
            'Kosten',
            'Algemene kaartstorting',
            'Bankstorting',
            'Bankstorting naar PP-rekening',
            'General Withdrawal',
            'Transfer to bank',
        ];
        const text = header + events.map((event) => row(`${event},EUR,"1,00",,`)).join('');
        const read = first('paypal-csv', `${text}${row('Reserve,EUR,"1,00",,')}`);
        expect(read.entries.map((entry) => entry.kind)).toEqual(events);
        expect(read.remarks).toEqual([{ not_booked: { count: 1 } }]);
    });

    test('lists the lines it cannot read in the order of the file', () => {
        const text =
            header +
            row('Express Checkout-betaling,USD,"-4,00",T1,') +
            row('Express Checkout-betaling,USD,x,T2,') +
            row('Algemene valutaomrekening,EUR,x,,T1');
        expect(first('paypal-csv', text).remarks).toEqual([{ unreadable: { lines: [3, 4] } }]);
    });

    test('does not settle a payment whose conversion is of a third currency', () => {
        const text =
            header +
            row('Express Checkout-betaling,USD,"-4,00",T1,') +
            row('Algemene valutaomrekening,USD,"4,00",,T1') +
            row('Algemene valutaomrekening,EUR,"-3,00",,T1') +
            row('Express Checkout-betaling,USD,"-5,00",T2,') +
            row('Algemene valutaomrekening,EUR,"-4,00",,T2') +
            row('Algemene valutaomrekening,USD,"5,00",,T2') +
            row('Algemene valutaomrekening,GBP,"-1,00",,T2');
        const read = first('paypal-csv', text);
        expect(read.entries.map((entry) => entry.settled)).toEqual([euro(-300), null]);
        expect(read.remarks).toEqual([{ unsettled: { lines: [5] } }]);
    });
});

describe('a CSV export with headers', () => {
    const header =
        'Type,Product,Started Date,Completed Date,Description,Amount,Fee,Currency,State,Balance\n';
    const row = (amount: string, fee: string, currency: string) =>
        `TOPUP,Current,2026-04-06 09:00:00,2026-04-06 09:00:05,Top-Up,${amount},${fee},${currency},COMPLETED,12.00\n`;

    test('refuses a row of no currency, a fee that takes the amount past the largest, and nothing', () => {
        expect(refusal('revolut-csv', header + row('12.00', '0', ''))).toBe('bad_currency');
        expect(refusal('revolut-csv', header + row('9999999999999.99', '-1.00', 'EUR'))).toBe(
            'amount_out_of_range',
        );
        expect(refusal('revolut-csv', '')).toBe('not_this_format');
    });
});

describe('an ASN export', () => {
    const asn = (cells: Record<number, string>) => {
        const row =
            "02-04-2026,NL45LUNA0000000001,NL18LUNA0000000002,Jansen,,,,EUR,1000.00,EUR,-12.50,02-04-2026,02-04-2026,8810,INC,101,'E2E','x',4".split(
                ',',
            );
        for (const [at, cell] of Object.entries(cells)) {
            row[Number(at)] = cell;
        }
        return `${row.join(',')}\n`;
    };

    test('refuses a row of no day or of a currency it does not know', () => {
        expect(refusal('asn-csv', asn({ 0: '' }))).toBe('no_date');
        expect(refusal('asn-csv', asn({ 9: 'XX' }))).toBe('bad_currency');
    });

    test('reads a row of blank cells in the currency it is in', () => {
        const [entry] = first('asn-csv', asn({ 9: '', 12: '', 15: '', 16: '', 17: '' })).entries;
        expect(entry).toMatchObject({
            amount: euro(-1250),
            value_date: null,
            remittance: null,
            bank_reference: null,
        });
    });

    test('of a header alone has no statement, and with a narrow row is not one', () => {
        expect(statements('asn-csv', 'Datum,Je rekening\n')).toEqual([]);
        expect(refusal('asn-csv', 'Datum,Je rekening\n1,2\n')).toBe('not_this_format');
    });
});
