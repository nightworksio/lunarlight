// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Sentence } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { TraceStateError, TraceparentError } from '../src/context.ts';
import { ExportError } from '../src/export.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Sentence('acme.within', 'within');

test.each([
    [
        messages.traceparentMalformed(),
        'the traceparent is not of the form W3C Trace Context writes',
        'trace.traceparent.malformed',
        {},
    ],
    [
        messages.traceparentForbiddenVersion(),
        'the traceparent is of the version ff, which is none',
        'trace.traceparent.forbidden_version',
        {},
    ],
    [
        messages.traceparentTrailing(),
        'the traceparent of version 00 has more after its flags',
        'trace.traceparent.trailing',
        {},
    ],
    [
        messages.traceparentZeroTraceId(),
        'the traceparent names a trace that is all zero',
        'trace.traceparent.zero_trace_id',
        {},
    ],
    [
        messages.traceparentZeroParentId(),
        'the traceparent names a parent that is all zero',
        'trace.traceparent.zero_parent_id',
        {},
    ],
    [
        messages.tracestateMember(),
        'a member of the tracestate has no `=`',
        'trace.tracestate.member',
        {},
    ],
    [
        messages.tracestateKey(),
        'a key of the tracestate is not of the form W3C Trace Context writes',
        'trace.tracestate.key',
        {},
    ],
    [
        messages.tracestateValue(),
        'a value of the tracestate is not of the form W3C Trace Context writes',
        'trace.tracestate.value',
        {},
    ],
    [
        messages.tracestateRepeated(),
        'a key of the tracestate is given twice',
        'trace.tracestate.repeated',
        {},
    ],
    [
        messages.tracestateTooMany(),
        'the tracestate holds more than 32 members',
        'trace.tracestate.too_many',
        {},
    ],
    [
        messages.exportUnanswered('x-how', within),
        'the collector did not answer (x-how), and within',
        'trace.export.unanswered',
        { how: 'x-how', lost: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.exportRefused(2, within),
        'the collector answered 2, and within',
        'trace.export.refused',
        { status: 2, lost: { id: 'acme.within', arguments: {} } },
    ],
    [
        messages.exportFailed(2, within),
        'the collector answered with gRPC status 2, and within',
        'trace.export.failed',
        { status: 2, lost: { id: 'acme.within', arguments: {} } },
    ],
    [messages.lostTraces(2), '2 spans were lost', 'trace.lost.traces', { records: 2 }],
    [messages.lostMetrics(2), '2 data points were lost', 'trace.lost.metrics', { records: 2 }],
    [messages.lostLogs(2), '2 log records were lost', 'trace.lost.logs', { records: 2 }],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(new TraceparentError('trailing').said.id).toBe('trace.traceparent.trailing');
    expect(new TraceStateError('repeated').said.id).toBe('trace.tracestate.repeated');
    expect(JSON.stringify(ExportError.refused('logs', 401, 1).said)).toBe(
        '{"id":"trace.export.refused","arguments":{"status":401,"lost":{"id":"trace.lost.logs","arguments":{"records":1}}}}',
    );
});
