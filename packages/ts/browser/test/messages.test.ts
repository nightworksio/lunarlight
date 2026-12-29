// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Sentence } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { BrowserError } from '../src/error.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Sentence('acme.within', 'within');

test.each([
    [messages.reasonUnreadable(), 'the frame is not JSON', 'browser.reason.unreadable', {}],
    [
        messages.reasonTooLarge(),
        'the frame is longer than the run reads',
        'browser.reason.too_large',
        {},
    ],
    [
        messages.reasonTooDeep(),
        'the frame nests deeper than the run reads',
        'browser.reason.too_deep',
        {},
    ],
    [messages.reasonRepeated(), 'the frame names a member twice', 'browser.reason.repeated', {}],
    [
        messages.reasonMalformed(),
        'the frame is not written as the protocol writes one',
        'browser.reason.malformed',
        {},
    ],
    [messages.reasonNoPages(), 'the plan names no page', 'browser.reason.no_pages', {}],
    [
        messages.reasonTooManyPages(),
        'the plan names more pages than a run takes',
        'browser.reason.too_many_pages',
        {},
    ],
    [
        messages.reasonBadUrl(),
        "the page's address is no http or https URL a run takes",
        'browser.reason.bad_url',
        {},
    ],
    [
        messages.reasonBadMarker(),
        'the marker is no attribute name a run takes',
        'browser.reason.bad_marker',
        {},
    ],
    [
        messages.reasonBadViewport(),
        'the viewport has a side a run does not take',
        'browser.reason.bad_viewport',
        {},
    ],
    [
        messages.reasonBadScale(),
        'the device scale is outside what a run takes',
        'browser.reason.bad_scale',
        {},
    ],
    [
        messages.reasonTimedOut(),
        'the page was not shot within its time',
        'browser.reason.timed_out',
        {},
    ],
    [
        messages.reasonNavigation(),
        'the browser could not go to the page',
        'browser.reason.navigation',
        {},
    ],
    [
        messages.reasonCrashed(),
        "the page's tab crashed or was closed",
        'browser.reason.crashed',
        {},
    ],
    [
        messages.reasonRefused(),
        'the browser answered a command with an error',
        'browser.reason.refused',
        {},
    ],
    [
        messages.reasonBadMeasure(),
        'the page did not answer the measuring script as it writes',
        'browser.reason.bad_measure',
        {},
    ],
    [
        messages.reasonBadName(),
        "a marked element's name is not one a run takes",
        'browser.reason.bad_name',
        {},
    ],
    [
        messages.reasonDuplicateName(),
        'two marked elements have the same name',
        'browser.reason.duplicate_name',
        {},
    ],
    [
        messages.reasonTooMany(),
        'the page marks more elements or texts than a run shoots',
        'browser.reason.too_many',
        {},
    ],
    [
        messages.reasonBadRect(),
        'a rectangle is further out than any page reaches',
        'browser.reason.bad_rect',
        {},
    ],
    [
        messages.reasonBadImage(),
        "the browser's capture is not a PNG in base64",
        'browser.reason.bad_image',
        {},
    ],
    [messages.reasonClosed(), 'the connection to the browser ended', 'browser.reason.closed', {}],
    [
        messages.reasonBadSelector(),
        "a step's selector is not one a run takes",
        'browser.reason.bad_selector',
        {},
    ],
    [
        messages.reasonBadSteps(),
        'the steps do not begin by going somewhere and end by waiting',
        'browser.reason.bad_steps',
        {},
    ],
    [
        messages.reasonMisdirected(),
        'a step fills in a value on a host it is not bound to',
        'browser.reason.misdirected',
        {},
    ],
    [
        messages.reasonBadMargin(),
        'the margin around a text is wider than a run takes',
        'browser.reason.bad_margin',
        {},
    ],
    [
        messages.reasonElsewhere(),
        'the page is not of the origin a value was to be filled in at',
        'browser.reason.elsewhere',
        {},
    ],
    [
        messages.reasonUnfit(),
        'the page has nothing the step can be done to',
        'browser.reason.unfit',
        {},
    ],
    [
        messages.reasonNotPrepared(),
        'a step before the pages was not carried out',
        'browser.reason.not_prepared',
        {},
    ],
    [
        messages.atByte(within, 2),
        'within, at byte 2',
        'browser.at.byte',
        { reason: { id: 'acme.within', arguments: {} }, at: 2 },
    ],
    [
        messages.atPage(within, 2),
        'within, at page 2',
        'browser.at.page',
        { reason: { id: 'acme.within', arguments: {} }, at: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new BrowserError('closed').said)).toBe(
        '{"id":"browser.reason.closed","arguments":{}}',
    );
    expect(JSON.stringify(new BrowserError('unreadable', 7).said)).toBe(
        '{"id":"browser.at.byte","arguments":{"reason":{"id":"browser.reason.unreadable","arguments":{}},"at":7}}',
    );
    expect(new BrowserError('bad_url', 2).said.id).toBe('browser.at.page');
});
