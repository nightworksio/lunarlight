import { Message } from '@nightworksio/lunarlight-said';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    CallError,
    aroundAnswer,
    explainedUnanswered,
    explainedUnasked,
    explainedUnread,
    explainedUnused,
    httpRequest,
    jsonBodyOf,
    quotedAfter,
    tooLongClause,
    withJson,
} from '../src/index.ts';

test('a JSON request keeps what else it was', () => {
    const request = withJson(
        httpRequest({
            method: 'POST',
            url: SecretText.of('https://api.example/'),
            mostBytes: 10,
            repeatable: true,
        }),
        '{}',
    );
    expect([request.body, request.mostBytes, request.repeatable]).toEqual(['{}', 10, true]);
});

test('a refusal quotes its body withheld, with what is not UTF-8 replaced', () => {
    const body = Uint8Array.from([
        ...new TextEncoder().encode('bad '),
        0xff,
        ...new TextEncoder().encode(' input password=hunter2'),
    ]);
    const refused = (() => {
        try {
            jsonBodyOf({ status: 400, headers: [], body });
        } catch (error) {
            return error;
        }
        throw new Error('the refusal was read');
    })();
    expect(refused).toBeInstanceOf(CallError);
    expect(refused).toMatchObject({
        kind: 'status',
        answered: 'bad � input password=[REDACTED]',
    });
    expect(() => jsonBodyOf({ status: 503, headers: [], body: null })).toThrow(
        new CallError('status', 503),
    );
    expect(new CallError('status', 503).message).toBe('the service answered 503');
});

test("a success's type is read as the caller says, strictly by default", () => {
    const bare = {
        status: 200,
        headers: [['content-type', 'application/json; charset'] as const],
        body: '{}',
    };
    expect(jsonBodyOf(bare, 'lenient')).toBe('{}');
    expect(() => jsonBodyOf(bare)).toThrow(expect.objectContaining({ kind: 'not_json' }));
    expect(() => jsonBodyOf(bare, 'strict')).toThrow(expect.objectContaining({ kind: 'not_json' }));
    const html = { ...bare, headers: [['content-type', 'text/html; charset'] as const] };
    expect(() => jsonBodyOf(html, 'lenient')).toThrow(
        expect.objectContaining({ kind: 'not_json' }),
    );
});

test('a success hands over its bytes as they are', () => {
    const body = Uint8Array.of(0x7b, 0x7d);
    expect(jsonBodyOf({ status: 200, headers: [['content-type', 'application/json']], body })).toBe(
        body,
    );
});

test('a refusal says what it is, and what the service said where it said something', () => {
    expect(new CallError('status', 503, 'busy').message).toBe('the service answered 503: busy');
    expect(new CallError('too_long', 200).message).toBe('the answer is longer than is read');
    expect(new CallError('too_long', 200, null, 1_048_576).message).toBe(
        'the answer is longer than is read, which is 1048576 bytes',
    );
    expect(new CallError('too_long', 200, null, 1).message).toBe(
        'the answer is longer than is read, which is 1 byte',
    );
    expect(new CallError('not_json', 200).message).toBe('the answer is not JSON');
    expect(new CallError('not_json', 200).name).toBe('CallError');
});

test('a limit is worded with its unit agreeing, and no limit is worded at all', () => {
    expect(tooLongClause(1)).toBe(', which is 1 byte');
    expect(tooLongClause(0)).toBe(', which is 0 bytes');
    expect(tooLongClause(4096)).toBe(', which is 4096 bytes');
    expect(tooLongClause(undefined)).toBe('');
});

test('a client puts the limit and the status around its own message', () => {
    const reason = new Message('acme.reason', 'the answer is too long');
    const around = (answer: { mostBytes?: number; status?: number }): [string, string] => {
        const said = aroundAnswer(reason, answer);
        return [said.english, JSON.stringify(said.said)];
    };
    const own = '{"id":"acme.reason","arguments":{}}';
    const within = (most: number): string =>
        `{"id":"http.answer.limit","arguments":{"fault":${own},"most":${most}}}`;
    expect(aroundAnswer(reason, {})).toBe(reason);
    expect(around({ mostBytes: 1 })).toEqual([
        'the answer is too long, which is 1 byte',
        within(1),
    ]);
    expect(around({ mostBytes: 0 })).toEqual([
        'the answer is too long, which is 0 bytes',
        within(0),
    ]);
    expect(around({ mostBytes: 4096, status: 200 })).toEqual([
        'the answer is too long, which is 4096 bytes (200)',
        `{"id":"http.answer.status","arguments":{"fault":${within(4096)},"status":200}}`,
    ]);
    expect(around({ status: 503 })).toEqual([
        'the answer is too long (503)',
        `{"id":"http.answer.status","arguments":{"fault":${own},"status":503}}`,
    ]);
    // A client that reads an answer however long it is names no limit.
    expect(aroundAnswer(reason, { mostBytes: Number.POSITIVE_INFINITY })).toBe(reason);
});

test('what a service said is quoted last, and is private', () => {
    const reason = new Message('acme.reason', 'refused');
    expect(quotedAfter(reason, undefined)).toBe(reason);
    expect(quotedAfter(reason, '')).toBe(reason);
    const said = quotedAfter(reason, 'no scope');
    expect(said.english).toBe('refused: no scope');
    expect(JSON.stringify(said.said)).toBe(
        '{"id":"http.answer.said","arguments":{"fault":{"id":"acme.reason","arguments":{}},"said":null}}',
    );
});

test('what every client explains alike is said of the service', () => {
    const unused = 'Nothing the service answered was used.';
    expect(explainedUnasked().english).toBe('Nothing was asked of the service.');
    expect(explainedUnused().english).toBe(unused);
    expect(explainedUnanswered().map(({ english }) => english)).toEqual([
        'The service did not answer.',
        'The request may or may not have reached it.',
        'Check that the service can be reached from here, then try again.',
    ]);
    expect(explainedUnread().map(({ english }) => english)).toEqual([
        "The service's answer cannot be read.",
        unused,
        'Try again later, and report the service if it answers the same.',
    ]);
});

test('an answer too long names the limit its client read it within, not the one asked for', () => {
    const typed = [['content-type', 'application/json']] as const;
    const refused = (status: number, body: string | null, mostBytes?: number): CallError => {
        try {
            const read = mostBytes === undefined ? {} : { mostBytes };
            jsonBodyOf({ status, headers: typed, body, ...read });
        } catch (error) {
            if (error instanceof CallError) {
                return error;
            }
            throw error;
        }
        throw new Error('the answer was read');
    };
    const long = refused(200, null, 65_536);
    expect([long.kind, long.mostBytes]).toEqual(['too_long', 65_536]);
    expect(long.message).toBe('the answer is longer than is read, which is 65536 bytes');
    expect(refused(200, null).mostBytes).toBeUndefined();
    // Only a body too long names a limit.
    expect(refused(503, null, 65_536).mostBytes).toBeUndefined();
    expect(new CallError('not_json', 200, undefined, 4).message).toBe('the answer is not JSON');
    expect(new CallError('not_json', 200, undefined, 4).mostBytes).toBeUndefined();
});
