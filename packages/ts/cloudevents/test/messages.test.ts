// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.kindJson(), 'the document is not JSON', 'cloudevents.kind.json', {}],
    [messages.kindRepeated(), 'a name is given twice', 'cloudevents.kind.repeated', {}],
    [messages.kindTooLarge(), 'the event is longer than is read', 'cloudevents.kind.too_large', {}],
    [
        messages.kindTooDeep(),
        'the document nests deeper than is read',
        'cloudevents.kind.too_deep',
        {},
    ],
    [
        messages.kindTooManyExtensions(),
        'the event has more extensions than are read',
        'cloudevents.kind.too_many_extensions',
        {},
    ],
    [
        messages.kindTooManyEvents(),
        'the batch has more events than are read',
        'cloudevents.kind.too_many_events',
        {},
    ],
    [
        messages.kindNotAnEvent(),
        'the document is no JSON object',
        'cloudevents.kind.not_an_event',
        {},
    ],
    [messages.kindNotABatch(), 'the document is no JSON array', 'cloudevents.kind.not_a_batch', {}],
    [
        messages.kindMode(),
        'the message is in a mode or a format that is not read',
        'cloudevents.kind.mode',
        {},
    ],
    [messages.kindMissing(), 'a required attribute is missing', 'cloudevents.kind.missing', {}],
    [messages.kindEmpty(), 'the attribute is empty', 'cloudevents.kind.empty', {}],
    [
        messages.kindSpecVersion(),
        'the event is of another version than 1.0',
        'cloudevents.kind.spec_version',
        {},
    ],
    [
        messages.kindName(),
        "an attribute's name is not one CloudEvents allows",
        'cloudevents.kind.name',
        {},
    ],
    [
        messages.kindType(),
        'the attribute is of a type it does not have',
        'cloudevents.kind.type',
        {},
    ],
    [
        messages.kindCharacters(),
        'the attribute holds a character none may hold',
        'cloudevents.kind.characters',
        {},
    ],
    [
        messages.kindEscape(),
        "the header's value is not escaped as an attribute's is",
        'cloudevents.kind.escape',
        {},
    ],
    [
        messages.kindUri(),
        'the attribute is no URI as RFC 3986 writes one',
        'cloudevents.kind.uri',
        {},
    ],
    [messages.kindMediaType(), 'the attribute is no media type', 'cloudevents.kind.media_type', {}],
    [
        messages.kindTime(),
        'the attribute is no moment as RFC 3339 writes one',
        'cloudevents.kind.time',
        {},
    ],
    [messages.kindData(), 'the data is not of its media type', 'cloudevents.kind.data', {}],
    [messages.kindBothData(), 'the event holds its data twice', 'cloudevents.kind.both_data', {}],
    [messages.kindBase64(), 'the data is not base64', 'cloudevents.kind.base64', {}],
    [
        messages.kindCharset(),
        'the data is in a character encoding that is not written',
        'cloudevents.kind.charset',
        {},
    ],
    [
        messages.partAttribute('x-attribute', within),
        'x-attribute: within',
        'cloudevents.part.attribute',
        { attribute: 'x-attribute', what: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.partEvent(3, within),
        'event 3: within',
        'cloudevents.part.event',
        { event: 3, what: { id: 'acme.within', arguments: {} } },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
