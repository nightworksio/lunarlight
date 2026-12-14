// Telling which format a file is in, and reading it as that.
//
// A person uploads "the export from my bank" and does not know what it is called. `detect` looks at
// the start of the file and nothing more: it parses no entry, so it is cheap enough to run on
// anything, and a file it names may still be refused by the reader.

import type { Format } from '../statement.ts';
import * as camt from './camt/index.ts';
import { DEFAULTS, type Told } from './limit.ts';
import * as coda from './coda/index.ts';
import * as named from './csv/named.ts';
import * as positional from './csv/positional.ts';
import { ASN, ING_NL, N26, REVOLUT } from './csv/profiles.ts';
import type { Row } from '@nightworksio/lunarlight-csv';

import { rows } from './csv/rows.ts';
import type { Open } from './model.ts';
import * as mt940 from './mt940/index.ts';
import * as paypal from './paypal.ts';
import { decode, lines, trimStart } from './text.ts';

/** How much of a file `detect` looks at. Every format names itself well before this. */
const HEAD = 8192;

/** Which CAMT message an XML document is: by the namespace it declares, or by its message element where a bank left the namespace out. */
function camtOf(head: string): Format | null {
    const marks: readonly (readonly [Format, string, string])[] = [
        ['camt052', 'xsd:camt.052.', 'BkToCstmrAcctRpt'],
        ['camt053', 'xsd:camt.053.', 'BkToCstmrStmt'],
        ['camt054', 'xsd:camt.054.', 'BkToCstmrDbtCdtNtfctn'],
    ];
    const found =
        marks.find(([, namespace]) => head.includes(namespace)) ??
        marks.find(([, , element]) => head.includes(element));
    return found?.[0] ?? null;
}

/** Which CSV export a first row belongs to. */
function csvOf(first: Row): Format | null {
    if (paypal.speaks(first)) {
        return 'paypal-csv';
    }
    if (named.recognises(ING_NL, first)) {
        return 'ing-nl-csv';
    }
    if (named.recognises(N26, first)) {
        return 'n26-csv';
    }
    if (named.recognises(REVOLUT, first)) {
        return 'revolut-csv';
    }
    return positional.recognises(ASN, first) ? 'asn-csv' : null;
}

/** The rows of `head`, or nothing where they cannot be read as CSV. */
function rowsOf(head: string): readonly Row[] | undefined {
    try {
        return rows(head, ',', DEFAULTS);
    } catch {
        return undefined;
    }
}

/**
 * The text of the head of `bytes`, or nothing where it is no text. A cut through UTF-16 may part a
 * surrogate pair, whose first half is then alone at the end: the head without that unit is read
 * instead.
 */
function headOf(bytes: Uint8Array, cut: boolean): string | undefined {
    for (const length of cut ? [HEAD, HEAD - 2] : [HEAD]) {
        try {
            return decode(bytes.subarray(0, length));
        } catch {
            // No text at this length: the next, if there is one.
        }
    }
    return undefined;
}

/**
 * The format `bytes` are in, by how they start, or `null` when it is none this package reads. Only
 * the first eight kilobytes are looked at and no entry is parsed, so the answer is a promise of
 * nothing: the reader still decides whether the file can be read.
 */
export function detect(bytes: Uint8Array): Format | null {
    const cut = bytes.length > HEAD;
    const decoded = headOf(bytes, cut);
    if (decoded === undefined) {
        return null;
    }
    // What was cut off mid-line is not a line to judge by.
    const end = decoded.lastIndexOf('\n');
    const head = trimStart(cut && end >= 0 ? decoded.slice(0, end) : decoded);
    if (head.startsWith('<')) {
        return camtOf(head);
    }
    const all = lines(head);
    if (all.some((line) => trimStart(line).startsWith(':20:'))) {
        return 'mt940';
    }
    const [first] = all;
    if (first !== undefined && coda.heads(first)) {
        return 'coda';
    }
    const row = rowsOf(head)?.find((each) => !each.isBlank());
    return row === undefined ? null : csvOf(row);
}

/** Reads `bytes` as `format`. The three CAMT messages are read by one reader, which takes whichever of them the document is. */
export function readAs(format: Format, bytes: Uint8Array, told: Told): Open[] {
    switch (format) {
        case 'camt052':
        case 'camt053':
        case 'camt054':
            return camt.read(bytes, told);
        case 'mt940':
            return mt940.read(bytes, told);
        case 'coda':
            return coda.read(bytes, told);
        case 'paypal-csv':
            return paypal.read(bytes, told);
        case 'asn-csv':
            return positional.read(ASN, bytes, told);
        case 'ing-nl-csv':
            return named.read(ING_NL, bytes, told);
        case 'n26-csv':
            return named.read(N26, bytes, told);
        case 'revolut-csv':
            return named.read(REVOLUT, bytes, told);
    }
}
