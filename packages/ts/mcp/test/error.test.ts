import { expect, test } from 'vitest';

import { McpError, REASONS, type Reason, statusOf } from '../src/index.ts';
import { saysOf } from '../src/error.ts';

/** What each reason says, in the order Rust declares them. */
const SAYS: readonly (readonly [Reason, string])[] = [
    ['bad_name', 'a name or a URI is empty, too long, or holds a control character'],
    ['duplicate', 'a name or a URI is given twice'],
    ['too_many', 'there are more entries than the limits take'],
    ['bad_schema', 'the schema is not a JSON Schema object this server reads'],
    ['unasked', 'the ticket names no request the session holds'],
    ['mismatched', 'the outcome is of another kind than what was asked'],
    ['bad_structured', 'what the tool gave is not a JSON object within the limits'],
    ['off_schema', 'what the tool gave does not meet its output schema'],
    ['unsupported', "the outcome holds what the session's revision has no form for"],
    ['bad_progress', 'the progress is no finite number above the one before it'],
    ['too_large', 'the message is longer than the limits take'],
    ['not_utf8', 'the line is not UTF-8'],
    ['embedded_newline', 'the message holds a line end'],
    ['origin', "the request's Origin is not one the gate allows"],
    ['method', "the endpoint does not take the request's method"],
    ['not_acceptable', 'the request does not accept what the endpoint answers with'],
    ['bad_version', 'the request names a revision of the protocol that is not spoken'],
    ['bad_session', "the request's session id is not written as one"],
    ['no_session', 'the request names no session'],
    ['unknown_session', 'the request names a session that is not held'],
    ['bad_event_id', "the event id is none of the stream's"],
    ['forgotten', 'the events after the event id are kept no more'],
    ['bad_state', 'the state is not what a stream writes'],
    ['bad_retry', 'the wait is longer than a stream can say'],
    ['unrandom', 'the host gave no random bytes'],
];

test('each reason has its own name and its own sentence', () => {
    expect(REASONS).toEqual(SAYS.map(([reason]) => reason));
    for (const [reason, says] of SAYS) {
        const error = new McpError(reason);
        expect(error.kind).toBe(reason);
        expect(error.message).toBe(says);
        // A host that gave no random bytes is said as every package says it.
        expect(error.said.id).toBe(
            reason === 'unrandom' ? 'said.refused.host_unrandom' : `mcp.reason.${reason}`,
        );
        expect(saysOf(reason)).toBe(says);
        expect(error.detail).toBeUndefined();
        expect(error.status).toBe(statusOf(reason));
    }
});

test('a refusal over HTTP has its status and no other reason has one', () => {
    const refused = REASONS.filter((reason) => statusOf(reason) !== undefined);
    expect(refused.map((reason) => [reason, statusOf(reason)])).toEqual([
        ['origin', 403],
        ['method', 405],
        ['not_acceptable', 406],
        ['bad_version', 400],
        ['bad_session', 400],
        ['no_session', 400],
        ['unknown_session', 404],
        ['bad_event_id', 400],
        ['forgotten', 400],
    ]);
    expect(new McpError('unknown_session').status).toBe(404);
    expect(new McpError('unasked').status).toBeUndefined();
});

test('an error says its reason and the schema reader’s word', () => {
    const error = new McpError('off_schema', 'required');
    expect(error).toBeInstanceOf(Error);
    expect(error.name).toBe('McpError');
    expect(error.detail).toBe('required');
    expect(error.said.id).toBe('mcp.part.detail');
    expect(error.message).toBe('what the tool gave does not meet its output schema: required');
    expect(String(error)).toBe(
        'McpError: what the tool gave does not meet its output schema: required',
    );
});
