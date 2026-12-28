// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.reasonBadName(),
        'a name or a URI is empty, too long, or holds a control character',
        'mcp.reason.bad_name',
        {},
    ],
    [messages.reasonDuplicate(), 'a name or a URI is given twice', 'mcp.reason.duplicate', {}],
    [
        messages.reasonTooMany(),
        'there are more entries than the limits take',
        'mcp.reason.too_many',
        {},
    ],
    [
        messages.reasonBadSchema(),
        'the schema is not a JSON Schema object this server reads',
        'mcp.reason.bad_schema',
        {},
    ],
    [
        messages.reasonUnasked(),
        'the ticket names no request the session holds',
        'mcp.reason.unasked',
        {},
    ],
    [
        messages.reasonMismatched(),
        'the outcome is of another kind than what was asked',
        'mcp.reason.mismatched',
        {},
    ],
    [
        messages.reasonBadStructured(),
        'what the tool gave is not a JSON object within the limits',
        'mcp.reason.bad_structured',
        {},
    ],
    [
        messages.reasonOffSchema(),
        'what the tool gave does not meet its output schema',
        'mcp.reason.off_schema',
        {},
    ],
    [
        messages.reasonUnsupported(),
        "the outcome holds what the session's revision has no form for",
        'mcp.reason.unsupported',
        {},
    ],
    [
        messages.reasonBadProgress(),
        'the progress is no finite number above the one before it',
        'mcp.reason.bad_progress',
        {},
    ],
    [
        messages.reasonTooLarge(),
        'the message is longer than the limits take',
        'mcp.reason.too_large',
        {},
    ],
    [messages.reasonNotUtf8(), 'the line is not UTF-8', 'mcp.reason.not_utf8', {}],
    [
        messages.reasonEmbeddedNewline(),
        'the message holds a line end',
        'mcp.reason.embedded_newline',
        {},
    ],
    [
        messages.reasonOrigin(),
        "the request's Origin is not one the gate allows",
        'mcp.reason.origin',
        {},
    ],
    [
        messages.reasonMethod(),
        "the endpoint does not take the request's method",
        'mcp.reason.method',
        {},
    ],
    [
        messages.reasonNotAcceptable(),
        'the request does not accept what the endpoint answers with',
        'mcp.reason.not_acceptable',
        {},
    ],
    [
        messages.reasonBadVersion(),
        'the request names a revision of the protocol that is not spoken',
        'mcp.reason.bad_version',
        {},
    ],
    [
        messages.reasonBadSession(),
        "the request's session id is not written as one",
        'mcp.reason.bad_session',
        {},
    ],
    [messages.reasonNoSession(), 'the request names no session', 'mcp.reason.no_session', {}],
    [
        messages.reasonUnknownSession(),
        'the request names a session that is not held',
        'mcp.reason.unknown_session',
        {},
    ],
    [
        messages.reasonBadEventId(),
        "the event id is none of the stream's",
        'mcp.reason.bad_event_id',
        {},
    ],
    [
        messages.reasonForgotten(),
        'the events after the event id are kept no more',
        'mcp.reason.forgotten',
        {},
    ],
    [
        messages.reasonBadState(),
        'the state is not what a stream writes',
        'mcp.reason.bad_state',
        {},
    ],
    [
        messages.reasonBadRetry(),
        'the wait is longer than a stream can say',
        'mcp.reason.bad_retry',
        {},
    ],
    [messages.reasonUnrandom(), 'the host gave no random bytes', 'mcp.reason.unrandom', {}],
    [
        messages.partDetail(within, 'n-detail'),
        'within: n-detail',
        'mcp.part.detail',
        { what: { id: 'acme.within', arguments: {} }, detail: 'n-detail' },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
