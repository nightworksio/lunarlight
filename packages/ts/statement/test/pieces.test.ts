// The pieces of the package's own reader, each held to its bounds and its words, which the vectors
// reach only at a case or two.
import { describe, expect, test } from 'vitest';

import { StatementError, read } from '../src/index.ts';
import * as amount from '../src/own/amount.ts';
import * as date from '../src/own/date.ts';
import { detect } from '../src/own/format.ts';
import * as named from '../src/own/csv/named.ts';
import * as positional from '../src/own/csv/positional.ts';
import { ASN, ING_NL } from '../src/own/csv/profiles.ts';
import { rows } from '../src/own/csv/rows.ts';
import { DEFAULTS } from '../src/own/limit.ts';
import { written } from '../src/own/model.ts';
import { coded } from '../src/own/mt940/coded.ts';
import { parse as narrative } from '../src/own/mt940/narrative.ts';
import { MOST_MINOR, directed, exponent, money, negated } from '../src/own/money.ts';
import * as refused from '../src/own/refused.ts';
import { Flaw } from '../src/own/refused.ts';
import { lineOf, lines, words } from '../src/own/text.ts';

const euro = (minor: number) => ({ minor, currency: 'EUR' });
const encode = (text: string) => new TextEncoder().encode(text);

describe('an amount', () => {
    test("is counted at its currency's decimals, as ISO 4217 has them", () => {
        const decimals: [number, string[]][] = [
            [
                0,
                [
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
                ],
            ],
            [3, ['BHD', 'IQD', 'JOD', 'KWD', 'LYD', 'OMR', 'TND']],
            [4, ['CLF', 'UYW']],
            [2, ['EUR', 'ZZZ']],
        ];
        for (const [places, codes] of decimals) {
            for (const code of codes) {
                expect(exponent(code), code).toBe(places);
            }
        }
    });

    test('is held to fifteen digits either side of zero, and zero has no sign', () => {
        expect(money(MOST_MINOR, 'EUR')).toEqual(euro(MOST_MINOR));
        expect(money(-MOST_MINOR - 1, 'EUR')).toBeUndefined();
        expect(Object.is(money(-0, 'EUR')?.minor, 0)).toBe(true);
        expect(Object.is(negated(euro(0)).minor, 0)).toBe(true);
        expect(Object.is(directed(euro(0), true).minor, 0)).toBe(true);
        expect(directed(euro(-5), false)).toEqual(euro(5));
        expect(amount.exact('9999999999999.99', '.', 'EUR')).toEqual(euro(MOST_MINOR));
    });

    test('has exactly its decimals after its point, and no point where it has none', () => {
        expect(amount.exact('100', '.', 'JPY')).toEqual({ minor: 100, currency: 'JPY' });
        expect(amount.exact('100.', '.', 'JPY')).toBe(Flaw.AMOUNT);
        expect(amount.exact('100', '.', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.exact('.50', '.', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.exact('-1.00', '.', 'EUR')).toEqual(euro(-100));
    });

    test('groups its whole digits in threes after one to three', () => {
        expect(amount.grouped('1.234,00', 'EUR')).toEqual(euro(123_400));
        expect(amount.grouped('123.456,00', 'EUR')).toEqual(euro(12_345_600));
        expect(amount.grouped('1.234.567,00', 'EUR')).toEqual(euro(123_456_700));
        for (const wrong of ['.123,00', '1234.567,00', '1.23,00', '1.234.56,00', '1.2345,00']) {
            expect(amount.grouped(wrong, 'EUR'), wrong).toBe(Flaw.AMOUNT);
        }
    });

    test('of SWIFT has no more decimals than its currency, zeros or not', () => {
        expect(amount.swift('1,5', 'EUR')).toEqual(euro(150));
        expect(amount.swift('1,000', 'EUR')).toBe(Flaw.AMOUNT);
    });

    test('of ISO 20022 is unsigned, and has zeros past its scale', () => {
        expect(amount.xml('1.000', 'EUR')).toEqual(euro(100));
        expect(amount.xml('1.001', 'EUR')).toBe(Flaw.AMOUNT);
    });

    test('of a spreadsheet takes every minus glyph and every decoration', () => {
        for (const minus of ['−', '–', '—', '﹣', '－']) {
            expect(amount.loose(`${minus}1.00`, '.', 'EUR'), minus).toEqual(euro(-100));
        }
        for (const decoration of [' ', ' ', ' ', '€', '$', '£', '¥']) {
            expect(amount.loose(`1${decoration}000.00`, '.', 'EUR'), decoration).toEqual(
                euro(100_000),
            );
        }
        expect(amount.loose('1.00)', '.', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.loose('1.00x', '.', 'EUR')).toBe(Flaw.AMOUNT);
        expect(amount.loose('1.005', '.', 'EUR')).toEqual(euro(101));
        expect(amount.loose('1.004', '.', 'EUR')).toEqual(euro(100));
        expect(amount.loose('1,234.50', '.', 'EUR')).toEqual(euro(123_450));
        expect(amount.loose('.123,00', ',', 'EUR')).toBe(Flaw.AMOUNT);
    });
});

describe('a day', () => {
    test('is one of the calendar, in the years 1000 to 9999', () => {
        expect(date.day(1000, 1, 1)).toBe('1000-01-01');
        expect(date.day(9999, 12, 31)).toBe('9999-12-31');
        expect(date.day(2024, 2, 29)).toBe('2024-02-29');
        for (const [year, month, day] of [
            [999, 12, 31],
            [10_000, 1, 1],
            [2026, 1, 0],
            [2023, 2, 29],
        ] as const) {
            expect(date.day(year, month, day), `${year}-${month}-${day}`).toBe(Flaw.DATE);
        }
    });

    test('of two digits is in the century within fifty years either way', () => {
        expect(date.century(76, 2026)).toBe(2076);
        expect(date.century(77, 2026)).toBe(1977);
        expect(date.century(40, 2090)).toBe(2040);
        expect(date.century(39, 2090)).toBe(2139);
    });

    test('of an entry is in the year of its value day, but more than half a year off', () => {
        expect(date.entryYearOffset(7, 1)).toBe(0);
        expect(date.entryYearOffset(8, 1)).toBe(-1);
        expect(date.entryYearOffset(1, 7)).toBe(0);
        expect(date.entryYearOffset(1, 8)).toBe(1);
    });

    test('is read from digits alone, as many as it is written in', () => {
        expect([date.number(''), date.number('a1'), date.number('07')]).toEqual([
            undefined,
            undefined,
            7,
        ]);
        expect(date.two('07')).toBe(7);
        expect(date.swift('260115', 2026)).toBe('2026-01-15');
        expect(date.swift('a60115', 2026)).toBe(Flaw.DATE);
        expect(date.swift('2601', 2026)).toBe(Flaw.DATE);
        expect(date.coda('150126', 2026)).toBe('2026-01-15');
        expect(date.coda('1501', 2026)).toBe(Flaw.DATE);
        expect(date.coda('15012a', 2026)).toBe(Flaw.DATE);
    });

    test('of ISO 8601 has a time only after a T', () => {
        expect(date.iso('2026-01-15')).toBe('2026-01-15');
        expect(date.iso('2026-01-15T10:00:00')).toBe('2026-01-15');
        expect(date.iso('2026-01-15 10:00')).toBe(Flaw.DATE);
        expect(date.iso('2026-01-1')).toBe(Flaw.DATE);
    });

    test('of a pattern has its length and a digit where the pattern has one', () => {
        expect(date.patterned('DD-MM-YYYY', '15-01-2026')).toBe('2026-01-15');
        expect(date.patterned('DD-MM-YYYY', '15-01-20261')).toBe(Flaw.DATE);
        expect(date.patterned('DD-MM-YYYY', '15-01-2O26')).toBe(Flaw.DATE);
        expect(date.patterned('##DD-MM-YYYY', '0115-01-2026')).toBe('2026-01-15');
        expect(date.patterned('##DD-MM-YYYY', 'x115-01-2026')).toBe(Flaw.DATE);
        expect(date.patterned('DD-MM-YYYY', '15/01/2026')).toBe(Flaw.DATE);
        expect(date.patterned('DD-MM-YYYY', '\u{1d7d9}5-01-2026')).toBe(Flaw.DATE);
    });

    test('of an American export has a month and a day of one or two digits and a year of four', () => {
        expect(date.slashed('1/15/2026')).toBe('2026-01-15');
        expect(date.slashed('01/15/2026')).toBe('2026-01-15');
        for (const wrong of ['001/15/2026', '1/015/2026', '1/15/02026', '/15/2026', '1//2026']) {
            expect(date.slashed(wrong), wrong).toBe(Flaw.DATE);
        }
        expect(date.slashed('2026-01-15')).toBe('2026-01-15');
    });
});

describe('a text', () => {
    test('has the words between its runs of white space', () => {
        expect(words(' a \u0085 b　')).toEqual(['a', 'b']);
    });

    test('has its lines as Rust has them', () => {
        expect(lines('a\r\nb\r')).toEqual(['a', 'b\r']);
        expect(lines('a\n')).toEqual(['a']);
        expect(lines('a\n\n')).toEqual(['a', '']);
        expect(lines('')).toEqual([]);
    });

    test('says the line an offset is on', () => {
        const text = 'a\nb\nc';
        expect([0, 1, 2, 3, 4, 5].map((offset) => lineOf(text, offset))).toEqual([
            1, 1, 2, 2, 3, 3,
        ]);
    });
});

test('each refusal is worded as the Rust crate words it', () => {
    const said: [StatementError, string, string][] = [
        [refused.tooLarge(9), 'too_large', 'the file is larger than 9 bytes'],
        [refused.lineTooLong(3, 9), 'line_too_long', 'line 3 is longer than 9 bytes'],
        [refused.tooManyLines(9), 'too_many_lines', 'the file has more than 9 lines'],
        [
            refused.fieldTooLong(3, 9),
            'field_too_long',
            'the field ending on line 3 is longer than 9 bytes',
        ],
        [refused.tooManyCells(3, 9), 'too_many_cells', 'the row on line 3 has more than 9 cells'],
        [refused.tooManyFileCells(9), 'too_many_file_cells', 'the file has more than 9 cells'],
        [refused.tooManyEntries(9), 'too_many_entries', 'the file holds more than 9 entries'],
        [refused.tooDeep(9), 'too_deep', 'the XML nests deeper than 9 elements'],
        [refused.tooLarge(1), 'too_large', 'the file is larger than 1 byte'],
        [refused.lineTooLong(3, 1), 'line_too_long', 'line 3 is longer than 1 byte'],
        [refused.tooManyLines(1), 'too_many_lines', 'the file has more than 1 line'],
        [
            refused.fieldTooLong(3, 1),
            'field_too_long',
            'the field ending on line 3 is longer than 1 byte',
        ],
        [refused.tooManyCells(3, 1), 'too_many_cells', 'the row on line 3 has more than 1 cell'],
        [refused.tooManyFileCells(1), 'too_many_file_cells', 'the file has more than 1 cell'],
        [refused.tooManyEntries(1), 'too_many_entries', 'the file holds more than 1 entry'],
        [refused.tooDeep(1), 'too_deep', 'the XML nests deeper than 1 element'],
        [refused.notText(), 'not_text', 'the file is not text in the encoding its format uses'],
        [refused.unreadable('timed out'), 'unreadable', 'the file could not be read (timed out)'],
        [refused.dtd(3), 'dtd', 'line 3 declares a document type'],
        [refused.entity(3), 'entity', 'line 3 refers to an entity XML does not define'],
        [refused.notThisFormat(), 'not_this_format', 'the file is not the format it was read as'],
        [refused.malformed(3), 'malformed', 'line 3 is not shaped as the format requires'],
        [
            refused.badTotal(3),
            'bad_total',
            'the totals on line 3 are not those of the records before it',
        ],
        [refused.badAmount(3), 'bad_amount', 'the amount on line 3 is not a number'],
        [refused.amountOutOfRange(3), 'amount_out_of_range', 'the amount on line 3 is too large'],
        [refused.badDate(3), 'bad_date', 'the date on line 3 is not a day'],
        [refused.badCurrency(3), 'bad_currency', 'the currency on line 3 is not three letters'],
        [
            refused.badDirection(3),
            'bad_direction',
            'line 3 does not say whether the money came in or went out',
        ],
        [
            refused.noAccount(3),
            'no_account',
            'the entry on line 3 comes before any account is named',
        ],
        [
            refused.noCurrency(3),
            'no_currency',
            'the entry on line 3 comes before any currency is stated',
        ],
        [refused.noDate(3), 'no_date', 'the entry on line 3 states no day'],
        [refused.missingColumn('Datum'), 'missing_column', 'the header has no `Datum` column'],
        [refused.duplicateColumn(), 'duplicate_column', 'the header names a column twice'],
        [refused.raggedRow(3), 'ragged_row', 'the row on line 3 is not as wide as the header'],
        [
            refused.unknownEvent(3),
            'unknown_event',
            'the row on line 3 is of an event the profile does not know',
        ],
        [
            refused.unsupportedLanguage(),
            'unsupported_language',
            'the header matches no language the reader has a profile for',
        ],
    ];
    for (const [error, kind, message] of said) {
        expect([error.kind, error.message]).toEqual([kind, message]);
        expect(error.said.id).toBe(`statement.kind.${kind}`);
        // The wasm module hands over the kind, and each value as a text by its name.
        const values: Record<string, string> = {};
        for (const { name, argument } of error.said.given) {
            if (argument.kind === 'whole' || argument.kind === 'text') {
                values[name] = String(argument.value);
            }
        }
        const again = refused.refusal(kind, values);
        expect([again?.kind, again?.message, again?.said]).toEqual([kind, message, error.said]);
        expect(again?.said.given).toEqual(error.said.given);
    }
    expect(refused.refusal('torn', {})).toBeUndefined();
});

describe('a format', () => {
    const camt = (...parts: string[]) => encode(`<?xml version="1.0"?>${parts.join('')}`);

    test('of XML is told by its namespace first, and by its message where it has none', () => {
        const namespace = 'urn:iso:std:iso:20022:tech:xsd:camt.053.001.02';
        expect(detect(camt(`<Document xmlns="${namespace}"><BkToCstmrAcctRpt>`))).toBe('camt053');
        expect(detect(camt('<Document><BkToCstmrStmt>'))).toBe('camt053');
        expect(detect(camt('<Document><Other>'))).toBeNull();
    });

    test('is judged by the whole lines of a head cut off, and by all of one that is not', () => {
        // A file of exactly the head is not cut, and its last line counts.
        const whole = `${'x'.repeat(8186)}\n:20:1`;
        expect(encode(whole)).toHaveLength(8192);
        expect(detect(encode(whole))).toBe('mt940');
        expect(detect(encode(`x\n:20:${'x'.repeat(9000)}`))).toBeNull();
        expect(detect(encode(`\n:20:${'x'.repeat(9000)}`))).toBeNull();
        expect(detect(encode(`${' '.repeat(8188)}:20:${'x'.repeat(100)}`))).toBe('mt940');
        expect(detect(encode('a\n:20:1'))).toBe('mt940');
        expect(detect(encode(''))).toBeNull();
    });
});

describe('a limit', () => {
    const file = ':20:1\n:25:NL1\n:28C:1\n:60F:C260101EUR0,00\n:62F:C260101EUR0,00\n';
    const bytes = encode(file);
    const reads = (limits: Record<string, number>) =>
        read(bytes, { format: 'mt940', year: 2026, limits }).statements.length;

    test('is reached and not passed by a file of as much as it allows', () => {
        expect(reads({ bytes: bytes.length, lines: 5, line: 19 })).toBe(1);
        for (const limits of [{ bytes: bytes.length - 1 }, { lines: 4 }, { line: 18 }]) {
            expect(() => reads(limits), JSON.stringify(limits)).toThrow(StatementError);
        }
    });
});

test("an entry's raw fields are answered in the order of their names' bytes", () => {
    const raw = new Map([
        ['b', 'two'],
        ['B', 'one'],
        ['a', 'three'],
    ]);
    const statement = written({ entries: [{ raw }] } as unknown as Parameters<typeof written>[0]);
    expect(Object.keys(statement.entries[0]?.raw ?? {})).toEqual(['B', 'a', 'b']);
});

test('a year is a whole number', () => {
    expect(() => read(encode(''), { year: 2026.5 })).toThrow(TypeError);
    expect(() => read(encode(''), { year: '2026' as unknown as number })).toThrow(TypeError);
});

describe('a narrative of code words', () => {
    const said = (content: string) => {
        const read = coded(content);
        return [read?.account, read?.name, read?.description, read?.keywords];
    };

    test('closed by slashes reads each in the order, and a later one alone ends one', () => {
        expect(said('/RTRN/r/')).toEqual([undefined, undefined, undefined, [['RTRN', 'r']]]);
        expect(said('/CREF/x//PREF/y//IREF/z/')).toEqual([
            undefined,
            undefined,
            undefined,
            [
                ['CREF', 'x'],
                ['PREF', 'y'],
                ['IREF', 'z'],
            ],
        ]);
        expect(said('/EREF/a//EREF/b/')[3]).toEqual([['EREF', 'a//EREF/b']]);
        expect(said('/EREF///REMI/USTD//x/')).toEqual([
            undefined,
            undefined,
            'x',
            [
                ['EREF', ''],
                ['REMI', 'USTD//x'],
            ],
        ]);
        expect(said('/EREF/a//REMI/x/')).toEqual([
            undefined,
            undefined,
            undefined,
            [
                ['EREF', 'a'],
                ['REMI', 'x'],
            ],
        ]);
    });

    test('in running text reads each by its name, the first of a name kept', () => {
        expect(
            said(
                '/trtp/X /ordp//id/a /benm//id/b /addr/c /bban/d /iref/e /isdt/f /svcl/g /swoc/h /swod/i /sha1/j',
            ),
        ).toEqual([
            'd',
            undefined,
            undefined,
            [
                ['TRTP', 'X'],
                ['ORDP', 'a'],
                ['BENM', 'b'],
                ['ADDR', 'c'],
                ['BBAN', 'd'],
                ['IREF', 'e'],
                ['ISDT', 'f'],
                ['SVCL', 'g'],
                ['SWOC', 'h'],
                ['SWOD', 'i'],
                ['SHA1', 'j'],
            ],
        ]);
        expect(said('/trtp//name/x')[3]).toEqual([
            ['TRTP', ''],
            ['NAME', 'x'],
        ]);
        expect(said('/trtp/x /name/a /name/b')[3]).toEqual([
            ['TRTP', 'x'],
            ['NAME', 'a'],
        ]);
    });

    test('in running text names the counterparty on the line above the code words alone', () => {
        expect(said('NL1 /name/Foo\n/trtp/x')).toEqual([
            'NL1',
            '/name/Foo',
            undefined,
            [['TRTP', 'x']],
        ]);
        expect(said('/trtp/x /name/n')).toEqual([
            undefined,
            'n',
            undefined,
            [
                ['TRTP', 'x'],
                ['NAME', 'n'],
            ],
        ]);
        expect(said('NL1\n/trtp/x')).toEqual([undefined, undefined, undefined, [['TRTP', 'x']]]);
        expect(said('NL1 Holder\n/trtp/x /bban/B1')).toEqual([
            'B1',
            'Holder',
            undefined,
            [
                ['TRTP', 'x'],
                ['BBAN', 'B1'],
            ],
        ]);
    });
});

describe('a structured narrative', () => {
    test('is a code of three digits and subfields, and anything else is free text', () => {
        for (const free of ['1a2?20x', '166 text', '16', '']) {
            expect(narrative(free), free).toMatchObject({ code: undefined, keywords: [] });
        }
        expect(narrative('1a2?20x').description).toBe('1a2?20x');
        expect(narrative('166 text').description).toBe('166 text');
        expect(narrative('166?20text?2?32Name')).toMatchObject({
            code: '166',
            name: 'Name',
            description: 'text',
            coded: false,
        });
    });

    test('lists its keywords in one order, wherever they are written', () => {
        const listed = [
            ['EREF', 'a'],
            ['SVWZ', 'b'],
        ];
        expect(narrative('166?20EREF+a+SVWZ+b').keywords).toEqual(listed);
        expect(narrative('166?20SVWZ+b+EREF+a').keywords).toEqual(listed);
    });

    test('reads a BIC to the next boundary, past its own first character', () => {
        expect(narrative('166?20BIC BIC X').keywords).toEqual([['BIC', 'BIC X']]);
        expect(narrative('166?20BIC LUNANL2A')).toMatchObject({
            keywords: [['BIC', 'LUNANL2A']],
            description: undefined,
        });
    });

    test('without a purpose text keeps what is not a keyword or its value', () => {
        expect(narrative('166?20EREF++KREF+x free').description).toBe('+');
    });
});

test('an MT940 entry of a structured narrative keeps its customer reference as its own', () => {
    const file = ':20:A\n:25:NL1\n:60F:C260101EUR0,00\n:61:2601020102D1,00NTRFREF-1\n';
    const [entry] =
        read(encode(`${file}:86:166?20text\n`), { year: 2026, format: 'mt940' }).statements[0]
            ?.entries ?? [];
    expect(entry?.end_to_end_id).toBe('REF-1');
});

describe('a CAMT document', () => {
    const camt = (body: string, limits?: Record<string, number>) =>
        read(encode(body), { year: 2026, format: 'camt053', limits });
    const refusal = (body: string, limits?: Record<string, number>) => {
        try {
            camt(body, limits);
        } catch (error) {
            return error instanceof StatementError ? error.kind : error;
        }
        return undefined;
    };
    const stmt = '<Stmt><Id>S</Id></Stmt>';

    test('is a Document of one of the messages, and their statements are read in each', () => {
        const two = `<Document><BkToCstmrStmt>${stmt}</BkToCstmrStmt><BkToCstmrStmt>${stmt}</BkToCstmrStmt></Document>`;
        expect(camt(two).statements).toHaveLength(2);
        expect(refusal(`<Other><BkToCstmrStmt>${stmt}</BkToCstmrStmt></Other>`)).toBe(
            'not_this_format',
        );
        expect(refusal(`<Document><Other/><BkToCstmrStmt>${stmt}</BkToCstmrStmt></Document>`)).toBe(
            'not_this_format',
        );
    });

    test('reads what is within a message whole, whatever it is named', () => {
        const nested = `<Document><BkToCstmrStmt><Document/>${stmt}</BkToCstmrStmt></Document>`;
        expect(camt(nested).statements).toHaveLength(1);
        const inner = `<Document><BkToCstmrStmt><BkToCstmrStmt>${stmt}</BkToCstmrStmt></BkToCstmrStmt></Document>`;
        expect(camt(inner).statements).toHaveLength(0);
    });

    test('holds the text of every element of a tree to the field limit', () => {
        const deep =
            '<Document><BkToCstmrStmt><Stmt><Ntry><NtryDtls><TxDtls><AddtlTxInf>xxxxxxxxxx</AddtlTxInf></TxDtls></NtryDtls></Ntry></Stmt></BkToCstmrStmt></Document>';
        expect(refusal(deep, { field: 5 })).toBe('field_too_long');
    });

    test('numbers a statement by its electronic sequence before its legal one, in either order', () => {
        const numbered = (inside: string) =>
            camt(`<Document><BkToCstmrStmt><Stmt>${inside}</Stmt></BkToCstmrStmt></Document>`)
                .statements[0]?.sequence;
        expect(numbered('<LglSeqNb>1</LglSeqNb><ElctrncSeqNb>4</ElctrncSeqNb>')).toBe('4');
        expect(numbered('<ElctrncSeqNb>4</ElctrncSeqNb><LglSeqNb>1</LglSeqNb>')).toBe('4');
    });

    test('opens on a balance of an opening code alone', () => {
        const balance = (code: string, amount: string) =>
            `<Bal><Tp><CdOrPrtry><Cd>${code}</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">${amount}</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-01-01</Dt></Dt></Bal>`;
        const [read] = camt(
            `<Document><BkToCstmrStmt><Stmt>${balance('CLBD', '2.00')}${balance('PRCD', '1.00')}<Bal><Amt Ccy="EUR">3.00</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>2026-01-01</Dt></Dt></Bal></Stmt></BkToCstmrStmt></Document>`,
        ).statements;
        expect([read?.opening?.amount, read?.closing?.amount]).toEqual([euro(100), euro(200)]);
    });
});

/** The first row of the CSV `text`. */
const firstRow = (text: string) => {
    const [row] = rows(text, ',', DEFAULTS);
    if (row === undefined) {
        throw new Error('the text has no row');
    }
    return row;
};

describe('a CSV export with headers', () => {
    const header = (...names: string[]) =>
        `Datum,Naam / Omschrijving,Rekening,Tegenrekening,${names.join(',')},Mededelingen\n`;
    const row = (...cells: string[]) => `20260402,Jansen,NL1,NL2,${cells.join(',')},Contributie\n`;
    const told = { limits: DEFAULTS, year: 2026 };
    const ing = (text: string) => named.read(ING_NL, encode(text), told);
    const refusal = (reading: () => unknown) => {
        try {
            reading();
        } catch (error) {
            return error instanceof StatementError ? error.kind : error;
        }
        return undefined;
    };

    test('matches a header by its letters, in small letters and without white space', () => {
        const text =
            header('AfBij', 'BEDRAG (EUR)', 'Straße', 'Strasse', '', '') +
            row('Af', '"1,00"', '', '', '', '');
        const [statement] = ing(text);
        expect(statement?.entries[0]?.amount).toEqual(euro(-100));
    });

    test('is of a profile only where it has every column of its signature', () => {
        expect(refusal(() => ing(header('Bedrag (EUR)') + row('"1,00"')))).toBe('not_this_format');
        const head = firstRow(header('Af Bij', 'Bedrag (EUR)'));
        expect(named.recognises(ING_NL, head)).toBe(true);
        expect(named.recognises({ ...ING_NL, signature: [] }, head)).toBe(false);
    });

    test('lowers a direction as Unicode lowers it, past ASCII too', () => {
        const profile: named.Named = {
            ...ING_NL,
            amounts: { amount: 'Bedrag (EUR)', indicator: 'Af Bij', out: 'DÉBIT', into: 'CRÉDIT' },
            description: ['Naam / Omschrijving', 'Mededelingen'],
        };
        const amount = (cell: string) =>
            named.read(
                profile,
                encode(header('Af Bij', 'Bedrag (EUR)') + row(cell, '"1,00"')),
                told,
            )[0]?.entries[0]?.amount;
        expect(amount('débit')).toEqual(euro(-100));
        expect(amount('Crédit')).toEqual(euro(100));
    });

    test('of a direction that names only the way out takes anything else as the way in', () => {
        const profile: named.Named = {
            ...ING_NL,
            amounts: { amount: 'Bedrag (EUR)', indicator: 'Af Bij', out: 'Af', into: undefined },
            description: ['Naam / Omschrijving', 'Mededelingen'],
        };
        const [statement] = named.read(
            profile,
            encode(header('Af Bij', 'Bedrag (EUR)') + row('Anders', '"1,00"')),
            told,
        );
        expect(statement?.entries[0]).toMatchObject({
            amount: euro(100),
            remittance: 'Jansen / Contributie',
        });
    });
});

describe('an ASN export', () => {
    const cells =
        "02-04-2026,NL45LUNA0000000001,NL18LUNA0000000002,Jansen,,,,EUR,1000.00,EUR,-12.50,02-04-2026,02-04-2026,8810,INC,101,'E2E','x',4".split(
            ',',
        );
    const line = (edits: Record<number, string> = {}, width = 19) =>
        cells
            .slice(0, width)
            .map((cell, at) => edits[at] ?? cell)
            .join(',');

    test('is told by a first row of its width, with a day and an amount where they stand', () => {
        expect(detect(encode(`${line()}\n`))).toBe('asn-csv');
        for (const wrong of [line({}, 18), line({ 0: '2026-04-02' }), line({ 10: '-12,50' })]) {
            expect(detect(encode(`${wrong}\n`)), wrong).toBeNull();
        }
    });

    test('is told by its header, which a profile without one has none of', () => {
        const head = firstRow('Datum,Je rekening\n');
        expect(positional.recognises(ASN, head)).toBe(true);
        expect(positional.recognises({ ...ASN, header: [] }, head)).toBe(false);
    });

    test('that is empty is not one', () => {
        expect(() => read(encode(''), { year: 2026, format: 'asn-csv' })).toThrow(StatementError);
    });

    test('unwraps a description wrapped on both its sides alone', () => {
        const remittance = (description: string) =>
            read(encode(`${line({ 16: description, 17: '' })}\n`), {
                year: 2026,
                format: 'asn-csv',
            }).statements[0]?.entries[0]?.remittance;
        expect(remittance("'E2E'")).toBe('E2E');
        expect(remittance("E2E'")).toBe("E2E'");
        expect(remittance("'E2E")).toBe("'E2E");
        expect(remittance("'")).toBe("'");
    });
});

describe('an MT940 file', () => {
    const mt940 = (text: string) => read(encode(text), { year: 2026, format: 'mt940' });
    const narrative = (text: string) =>
        mt940(`:20:A\n:25:NL1\n:60F:C260101EUR0,00\n:61:2601020102D1,00NTRFNONREF\n:86:${text}`)
            .statements[0]?.entries[0]?.raw['narrative'];

    test('opens a field only on a line that starts with its tag', () => {
        expect(narrative('a\nx:20:b\n')).toBe('a\nx:20:b');
    });

    test('ends a message at a dash, and at the end of its envelope with more after it', () => {
        expect(narrative('a\n-}{5:{CHK:1}}\nb')).toBe('a');
        expect(narrative('a\n-\nb')).toBe('a');
    });

    test('reads a message whose envelope opens at the start of a line', () => {
        const [statement] = mt940('{4::20:A\n:25:NL1\n-}\n').statements;
        expect([statement?.id, statement?.account?.number]).toEqual(['A', 'NL1']);
    });

    test('names the line a field that cannot be read opens on', () => {
        expect(() => mt940(':20:A\n:25:NL1\n:60F:C260101EUR0,00\n:61:x\n')).toThrow(
            'line 4 is not shaped as the format requires',
        );
    });
});
