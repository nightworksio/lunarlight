// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { UnitsError } from '../src/error.ts';
import { TimeError } from '../src/time.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.sizeEmpty(), 'the text holds no size', 'units.size.empty', {}],
    [
        messages.sizeTooLong(),
        'the text is longer than any size is written in',
        'units.size.too_long',
        {},
    ],
    [
        messages.sizeNumber(),
        'the number is not digits with at most one point between them',
        'units.size.number',
        {},
    ],
    [
        messages.sizePlaces(),
        'the number has more than 18 digits after its point',
        'units.size.places',
        {},
    ],
    [messages.sizePartialByte(), 'a count of bytes has no fraction', 'units.size.partial_byte', {}],
    [
        messages.sizeUnit(),
        'the unit is none of B, kB, MB, GB, TB, PB, EB, KiB, MiB, GiB, TiB, PiB and EiB',
        'units.size.unit',
        {},
    ],
    [
        messages.sizeAmbiguous(),
        'the unit could mean thousands, 1024s or bits: write kB or KiB, MB or MiB, and so on',
        'units.size.ambiguous',
        {},
    ],
    [
        messages.sizeTooLarge(),
        'the size is more than 9223372036854775807 bytes',
        'units.size.too_large',
        {},
    ],
    [messages.timeEmpty(), 'the text holds no length of time or rate', 'units.time.empty', {}],
    [
        messages.timeTooLong(),
        'the text is longer than any length of time or rate is written in',
        'units.time.too_long',
        {},
    ],
    [
        messages.timeNumber(),
        'the number is not decimal digits alone, with no sign and no point',
        'units.time.number',
        {},
    ],
    [messages.timeUnit(), 'the unit is none of ms, s, m, h, d and w', 'units.time.unit', {}],
    [
        messages.timeAmbiguous(),
        'the unit is written in another case and could mean another length: write ms, s, m, h, d or w',
        'units.time.ambiguous',
        {},
    ],
    [
        messages.timeTooLarge(),
        'the length of time is more than 9007199254740991 milliseconds',
        'units.time.too_large',
        {},
    ],
    [messages.timeRate(), 'a rate is a count, a slash and a unit, as 5/m', 'units.time.rate', {}],
    [messages.timeZero(), 'a rate counts at least one', 'units.time.zero', {}],
    [messages.timeTooMany(), 'a rate counts at most 4294967295', 'units.time.too_many', {}],
    [
        messages.meant(within, 'x-symbol'),
        'within; did you mean `x-symbol`?',
        'units.meant',
        { what: { id: 'acme.within', arguments: {} }, symbol: 'x-symbol' },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new UnitsError('unit', 'MB').said)).toBe(
        '{"id":"units.meant","arguments":{"what":{"id":"units.size.unit","arguments":{}},"symbol":"MB"}}',
    );
    expect(JSON.stringify(new TimeError('zero').said)).toBe(
        '{"id":"units.time.zero","arguments":{}}',
    );
});
