// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Sentence } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { ExportError } from '../src/export.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Sentence('acme.within', 'within');

test.each([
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
    expect(JSON.stringify(ExportError.refused('logs', 401, 1).said)).toBe(
        '{"id":"trace.export.refused","arguments":{"status":401,"lost":{"id":"trace.lost.logs","arguments":{"records":1}}}}',
    );
});
