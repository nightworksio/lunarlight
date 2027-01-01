// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { HostNameError } from '../src/host.ts';
import * as messages from '../src/messages.ts';
import { TraceStateError, TraceparentError } from '../src/trace-context.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.baseCharacter(),
        'the URL holds a character a URL writes encoded',
        'http.base.character',
        {},
    ],
    [
        messages.baseHostNotAscii(),
        'the URL has a host past ASCII: write it in its ASCII form (xn--), which lunarlight-idna gives',
        'http.base.host_not_ascii',
        {},
    ],
    [messages.baseScheme(), 'the URL is neither https nor http', 'http.base.scheme', {}],
    [
        messages.basePlain(),
        'the URL is plain http to a host it may not be sent to',
        'http.base.plain',
        {},
    ],
    [messages.baseLogin(), 'the URL has a login in it', 'http.base.login', {}],
    [
        messages.baseHost(),
        'the URL has no host that every reader finds, or a port that is not a number up to 65535',
        'http.base.host',
        {},
    ],
    [messages.baseQuery(), 'the URL has a query', 'http.base.query', {}],
    [messages.baseFragment(), 'the URL has a fragment', 'http.base.fragment', {}],
    [
        messages.credentialRefused(),
        'the credential is empty, or holds a character its header cannot carry as it is written',
        'http.credential.refused',
        {},
    ],
    [
        messages.explainedCredentialWhat(),
        'A credential could not be carried in a header as it is.',
        'http.explained.credential.what',
        {},
    ],
    [
        messages.explainedCredentialMeans(),
        'No request carries it, so it is sent nowhere.',
        'http.explained.credential.means',
        {},
    ],
    [
        messages.explainedCredentialTodo(),
        'Give it as it was issued, of printable ASCII and spaces with no space or line end at either end, as the detail says.',
        'http.explained.credential.todo',
        {},
    ],
    [
        messages.explainedServiceUnasked(),
        'Nothing was asked of the service.',
        'http.explained.service.unasked',
        {},
    ],
    [
        messages.explainedServiceUnused(),
        'Nothing the service answered was used.',
        'http.explained.service.unused',
        {},
    ],
    [
        messages.explainedServiceUnansweredWhat(),
        'The service did not answer.',
        'http.explained.service.unanswered.what',
        {},
    ],
    [
        messages.explainedServiceUnansweredMeans(),
        'The request may or may not have reached it.',
        'http.explained.service.unanswered.means',
        {},
    ],
    [
        messages.explainedServiceUnansweredTodo(),
        'Check that the service can be reached from here, then try again.',
        'http.explained.service.unanswered.todo',
        {},
    ],
    [
        messages.explainedServiceUnreadWhat(),
        "The service's answer cannot be read.",
        'http.explained.service.unread.what',
        {},
    ],
    [
        messages.explainedServiceUnreadTodo(),
        'Try again later, and report the service if it answers the same.',
        'http.explained.service.unread.todo',
        {},
    ],
    [
        messages.traceparentMalformed(),
        'the traceparent is not of the form W3C Trace Context writes',
        'http.traceparent.malformed',
        {},
    ],
    [
        messages.traceparentForbiddenVersion(),
        'the traceparent is of the version ff, which is none',
        'http.traceparent.forbidden_version',
        {},
    ],
    [
        messages.traceparentTrailing(),
        'the traceparent of version 00 has more after its flags',
        'http.traceparent.trailing',
        {},
    ],
    [
        messages.traceparentZeroTraceId(),
        'the traceparent names a trace that is all zero',
        'http.traceparent.zero_trace_id',
        {},
    ],
    [
        messages.traceparentZeroParentId(),
        'the traceparent names a parent that is all zero',
        'http.traceparent.zero_parent_id',
        {},
    ],
    [
        messages.tracestateMember(),
        'a member of the tracestate has no `=`',
        'http.tracestate.member',
        {},
    ],
    [
        messages.tracestateKey(),
        'a key of the tracestate is not of the form W3C Trace Context writes',
        'http.tracestate.key',
        {},
    ],
    [
        messages.tracestateValue(),
        'a value of the tracestate is not of the form W3C Trace Context writes',
        'http.tracestate.value',
        {},
    ],
    [
        messages.tracestateRepeated(),
        'a key of the tracestate is given twice',
        'http.tracestate.repeated',
        {},
    ],
    [
        messages.tracestateTooMany(),
        'the tracestate holds more than 32 members',
        'http.tracestate.too_many',
        {},
    ],
    [
        messages.nameRefused(),
        'the name is empty or holds a character its header has no place for',
        'http.name.refused',
        {},
    ],
    [
        messages.unansweredUnsendable('x-url', 'x-reason'),
        'x-url cannot be sent as it is written: x-reason',
        'http.unanswered.unsendable',
        { url: null, reason: null },
    ],
    [
        messages.unansweredRefused('x-url', 'x-reason'),
        'x-url may not be reached: x-reason',
        'http.unanswered.refused',
        { url: null, reason: null },
    ],
    [
        messages.unansweredUnconnected('x-url', 'x-reason'),
        'x-url could not be reached: x-reason',
        'http.unanswered.unconnected',
        { url: null, reason: null },
    ],
    [
        messages.unansweredBroken('x-url', 'x-reason'),
        'x-url broke off before it answered: x-reason',
        'http.unanswered.broken',
        { url: null, reason: null },
    ],
    [
        messages.unansweredTimedOut('x-url', 'x-reason'),
        'x-url did not answer in time: x-reason',
        'http.unanswered.timed_out',
        { url: null, reason: null },
    ],
    [
        messages.answerLimit(within, 1),
        'within, which is 1 byte',
        'http.answer.limit',
        { fault: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.answerLimit(within, 4096),
        'within, which is 4096 bytes',
        'http.answer.limit',
        { fault: { id: 'acme.within', arguments: {} }, most: 4096 },
    ],
    [
        messages.answerStatus(within, 503),
        'within (503)',
        'http.answer.status',
        { fault: { id: 'acme.within', arguments: {} }, status: 503 },
    ],
    [
        messages.answerSaid(within, 'x-said'),
        'within: x-said',
        'http.answer.said',
        { fault: { id: 'acme.within', arguments: {} }, said: null },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test("an error of a host's name carries the id and the arguments of what it says", () => {
    expect(JSON.stringify(new HostNameError('numeric', 4).said)).toBe(
        '{"id":"said.joined.at_byte","arguments":{"what":{"id":"idna.host.numeric","arguments":{}},"at":4}}',
    );
});

test('a trace context that was not read says which refusal it was', () => {
    expect(new TraceparentError('trailing').said.id).toBe('http.traceparent.trailing');
    expect(new TraceStateError('repeated').said.id).toBe('http.tracestate.repeated');
});
