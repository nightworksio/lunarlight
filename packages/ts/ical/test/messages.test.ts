// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.kindLineTooLong(), 'a line is longer than is read', 'ical.kind.line_too_long', {}],
    [
        messages.kindTooManyComponents(),
        'the file has more components than are read',
        'ical.kind.too_many_components',
        {},
    ],
    [
        messages.kindTooManyProperties(),
        'the file has more properties than are read',
        'ical.kind.too_many_properties',
        {},
    ],
    [
        messages.kindTooManyParams(),
        'the file has more parameter values than are read',
        'ical.kind.too_many_params',
        {},
    ],
    [messages.kindTooDeep(), 'components nest deeper than is read', 'ical.kind.too_deep', {}],
    [messages.kindNotText(), 'a line is not UTF-8', 'ical.kind.not_text', {}],
    [messages.kindSyntax(), 'a line is not a content line', 'ical.kind.syntax', {}],
    [messages.kindUnclosed(), 'a component is not ended', 'ical.kind.unclosed', {}],
    [messages.kindMismatched(), 'an END ends no component begun', 'ical.kind.mismatched', {}],
    [messages.kindOutside(), 'a property is outside every component', 'ical.kind.outside', {}],
    [messages.kindEmpty(), 'the file holds no calendar', 'ical.kind.empty', {}],
    [
        messages.kindNotCalendar(),
        'a component outside every other is not a VCALENDAR',
        'ical.kind.not_calendar',
        {},
    ],
    [messages.kindSeveral(), 'the file holds more than one calendar', 'ical.kind.several', {}],
    [messages.kindValue(), 'a value cannot be read or written as its type', 'ical.kind.value', {}],
    [
        messages.kindEndAndDuration(),
        'an event has both an end and a duration',
        'ical.kind.end_and_duration',
        {},
    ],
    [messages.kindZone(), 'a time zone is neither defined nor known', 'ical.kind.zone', {}],
    [messages.kindYear(), 'a time is outside the years 0 to 9999', 'ical.kind.year', {}],
    [messages.kindName(), 'a name is not letters, digits and -', 'ical.kind.name', {}],
    [messages.kindControl(), 'a value holds a control character', 'ical.kind.control', {}],
    [
        messages.kindRecurrence(),
        'the times an event recurs at do not fit its start',
        'ical.kind.recurrence',
        {},
    ],
    [
        messages.kindCutShort(),
        'the calendar has more times than are worked out',
        'ical.kind.cut_short',
        {},
    ],
    [
        messages.partBytes(within, 1),
        'within, which is 1 byte',
        'ical.part.bytes',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partBytes(within, 2),
        'within, which is 2 bytes',
        'ical.part.bytes',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partComponents(within, 1),
        'within, which is 1 component',
        'ical.part.components',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partComponents(within, 2),
        'within, which is 2 components',
        'ical.part.components',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partProperties(within, 1),
        'within, which is 1 property',
        'ical.part.properties',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partProperties(within, 2),
        'within, which is 2 properties',
        'ical.part.properties',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partValues(within, 1),
        'within, which is 1 value',
        'ical.part.values',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partValues(within, 2),
        'within, which is 2 values',
        'ical.part.values',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
    [
        messages.partLevels(within, 1),
        'within, which is 1 level',
        'ical.part.levels',
        { what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partLevels(within, 2),
        'within, which is 2 levels',
        'ical.part.levels',
        { what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
