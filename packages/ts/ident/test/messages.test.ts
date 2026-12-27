// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.schemeGtin(), 'a GTIN', 'ident.scheme.gtin', {}],
    [messages.schemeIban(), 'an IBAN', 'ident.scheme.iban', {}],
    [messages.schemeVat(), 'an EU VAT number', 'ident.scheme.vat', {}],
    [messages.schemeKvk(), 'a KvK number', 'ident.scheme.kvk', {}],
    [messages.schemePostcode(), 'a Dutch postcode', 'ident.scheme.postcode', {}],
    [messages.schemePhone(), 'a phone number', 'ident.scheme.phone', {}],
    [messages.kindTooLong(), 'the text is longer than any is written', 'ident.kind.too_long', {}],
    [
        messages.kindCharacter(),
        'it holds a character none is written with',
        'ident.kind.character',
        {},
    ],
    [messages.kindEmpty(), 'it holds nothing but spaces and separators', 'ident.kind.empty', {}],
    [
        messages.kindCountry(),
        "its country's code is not one that has them",
        'ident.kind.country',
        {},
    ],
    [
        messages.kindLength(),
        'it has more or fewer characters than one has',
        'ident.kind.length',
        {},
    ],
    [messages.kindForm(), 'a character is not of the kind its place takes', 'ident.kind.form', {}],
    [
        messages.kindUnissued(),
        'a part of it is one that is never given out',
        'ident.kind.unissued',
        {},
    ],
    [messages.kindCheck(), 'its check digits do not hold', 'ident.kind.check', {}],
    [
        messages.kindNational(),
        'it is not written in international form, and is no national number where it is read',
        'ident.kind.national',
        {},
    ],
    [
        messages.refused(within, within),
        'not within: within',
        'ident.refused',
        {
            scheme: { id: 'acme.within', arguments: {} },
            fault: { id: 'acme.within', arguments: {} },
        },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
