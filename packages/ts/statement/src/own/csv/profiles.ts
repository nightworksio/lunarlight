// The profiles of the exports the package reads.

import type { Named } from './named.ts';
import type { Positional } from './positional.ts';

/** A plain export, which the profiles below are written from. */
const PLAIN: Named = {
    delimiter: ',',
    signature: [],
    date: 'Date',
    datePattern: 'YYYY-MM-DD',
    valueDate: undefined,
    amounts: { signed: 'Amount' },
    decimal: '.',
    currency: { fixed: 'EUR' },
    fee: undefined,
    description: [],
    name: undefined,
    account: undefined,
    ownAccount: undefined,
    reference: undefined,
    kind: undefined,
    state: undefined,
};

export const ING_NL: Named = {
    ...PLAIN,
    signature: ['Datum', 'Naam / Omschrijving', 'Af Bij', 'Bedrag (EUR)'],
    date: 'Datum',
    datePattern: 'YYYYMMDD',
    amounts: { amount: 'Bedrag (EUR)', indicator: 'Af Bij', out: 'Af', into: 'Bij' },
    decimal: ',',
    description: ['Mededelingen'],
    name: 'Naam / Omschrijving',
    account: 'Tegenrekening',
    ownAccount: 'Rekening',
};

export const N26: Named = {
    ...PLAIN,
    signature: ['Booking Date', 'Partner Name', 'Amount (EUR)'],
    date: 'Booking Date',
    valueDate: 'Value Date',
    amounts: { signed: 'Amount (EUR)' },
    description: ['Payment Reference'],
    name: 'Partner Name',
    account: 'Partner Iban',
};

export const REVOLUT: Named = {
    ...PLAIN,
    signature: ['Type', 'Started Date', 'Completed Date', 'Amount', 'Currency', 'State'],
    date: 'Completed Date',
    datePattern: 'YYYY-MM-DD ##:##:##',
    amounts: { signed: 'Amount' },
    currency: { column: 'Currency' },
    fee: 'Fee',
    name: 'Description',
    kind: 'Type',
    state: ['State', ['COMPLETED']],
};

export const ASN: Positional = {
    delimiter: ',',
    header: ['Datum', 'Je rekening'],
    widths: [19, 20],
    datePattern: 'DD-MM-YYYY',
    booked: 0,
    valueDate: 12,
    ownAccount: 1,
    account: 2,
    name: 3,
    currency: 9,
    fallback: 'EUR',
    amount: 10,
    decimal: '.',
    reference: 15,
    description: [16, 17],
    wrapper: "'",
};
