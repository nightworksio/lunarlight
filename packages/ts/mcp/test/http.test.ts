import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Limits, McpError, type Reason, http } from '../src/index.ts';
import { hello, notice, refusal, request } from './acme.ts';

const BOTH = ['Accept', 'application/json, text/event-stream'] as const;
const STREAM = ['Accept', 'text/event-stream'] as const;
const ABC = ['Mcp-Session-Id', 'abc'] as const;

/** A header of the name `name`. */
function named(name: string, value: string): readonly [string, string] {
    return [name, value];
}

/** What `gate` takes a post with the header `line` as: a post of a session's. */
function post(
    gate: http.Gate,
    line: readonly [string, string],
): Extract<http.Entry, { kind: 'post' }> {
    const entry = gate.judge('POST', [BOTH, line]);
    if (entry.kind !== 'post') {
        throw new Error(`it is no post: ${entry.kind}`);
    }
    return entry;
}

/** What `entry` is taken as, each part as a test compares it. */
function taken(entry: http.Entry): unknown[] {
    if (entry.kind === 'exchange') {
        return [entry.kind];
    }
    return [
        entry.kind,
        entry.named.session()?.expose(),
        entry.named.stated(),
        entry.named.revision(),
        entry.kind === 'listen' ? entry.resume?.toString() : undefined,
    ];
}

/** The reason `gate` refuses the request for. */
function refused(
    gate: http.Gate,
    method: string,
    headers: readonly (readonly [string, string])[],
): Reason {
    return refusal(() => gate.judge(method, headers))[0];
}

/** The headers of `answer`, each value shown. */
function shown(headers: http.Answer['headers']): [string, string][] {
    return headers.map(([name, value]) => [name, value.expose()]);
}

test('a post is taken with or without a session, in whatever case its headers come', () => {
    const gate = new http.Gate();
    expect(taken(gate.judge('POST', [BOTH]))).toEqual([
        'post',
        undefined,
        undefined,
        '2025-03-26',
        undefined,
    ]);
    const lower = [
        named('accept', 'application/json, text/event-stream'),
        named('mcp-session-id', 'abc'),
        named('mcp-protocol-version', '2025-06-18'),
    ];
    expect(taken(gate.judge('POST', lower))).toEqual([
        'post',
        'abc',
        '2025-06-18',
        '2025-06-18',
        undefined,
    ]);
    for (const revision of ['2025-03-26', '2025-11-25']) {
        const entry = gate.judge('POST', [BOTH, named('MCP-Protocol-Version', revision)]);
        expect(taken(entry)).toEqual(['post', undefined, revision, revision, undefined]);
    }
    // A post resumes nothing, so what it says of an event is not read.
    expect(taken(gate.judge('POST', [BOTH, named('Last-Event-ID', 'x')]))[0]).toBe('post');
});

test('a get listens and a delete ends, each of a session it names', () => {
    const gate = new http.Gate();
    expect(taken(gate.judge('GET', [STREAM, ABC]))).toEqual([
        'listen',
        'abc',
        undefined,
        '2025-03-26',
        undefined,
    ]);
    expect(taken(gate.judge('GET', [STREAM, ABC, named('Last-Event-ID', '3-7')]))).toEqual([
        'listen',
        'abc',
        undefined,
        '2025-03-26',
        '3-7',
    ]);
    const resumed = gate.judge('GET', [STREAM, ABC, named('last-event-id', '3-7')]);
    expect(resumed).toMatchObject({ kind: 'listen', resume: { stream: 3, sequence: 7 } });
    const ended = ['end', 'abc', undefined, '2025-03-26', undefined];
    expect(taken(gate.judge('DELETE', [ABC]))).toEqual(ended);
    expect(taken(gate.judge('DELETE', [ABC, named('Last-Event-ID', 'x')]))).toEqual(ended);
    expect(gate.judge('DELETE', [ABC])).not.toHaveProperty('resume');
    expect(refused(gate, 'GET', [BOTH])).toBe('no_session');
    expect(refused(gate, 'DELETE', [BOTH])).toBe('no_session');
    for (const last of ['3-07', 'x', '3', '', '-7', '3-', '4294967296-1']) {
        expect(refused(gate, 'GET', [BOTH, ABC, named('Last-Event-ID', last)]), last).toBe(
            'bad_event_id',
        );
    }
});

test('a method the endpoint does not take is refused', () => {
    const gate = new http.Gate();
    for (const method of ['PUT', 'PATCH', 'HEAD', 'OPTIONS', 'post', 'get', '']) {
        expect(refused(gate, method, [BOTH, ABC]), method).toBe('method');
    }
});

test('a gate with no sessions takes a post alone, and reads no session id', () => {
    const gate = new http.Gate().stateless();
    expect(refused(gate, 'GET', [BOTH, ABC])).toBe('method');
    expect(refused(gate, 'DELETE', [BOTH, ABC])).toBe('method');
    expect(refused(gate, 'PUT', [BOTH, ABC])).toBe('method');
    expect(taken(gate.judge('POST', [BOTH, named('Mcp-Session-Id', 'a b')]))).toEqual([
        'post',
        undefined,
        undefined,
        '2025-03-26',
        undefined,
    ]);
    expect(taken(new http.Gate([], true).judge('POST', [BOTH, ABC]))[1]).toBeUndefined();
    expect(taken(new http.Gate([], false).judge('POST', [BOTH, ABC]))[1]).toBe('abc');
    expect(taken(new http.Gate([]).judge('GET', [BOTH, ABC]))[0]).toBe('listen');
});

test('a request of an origin the gate was not given is refused', () => {
    const origin = (value: string): readonly [string, string] => ['Origin', value];
    expect(refused(new http.Gate(), 'POST', [BOTH, origin('https://app.example')])).toBe('origin');
    const gate = new http.Gate(['https://app.example']).origin('http://localhost:3000');
    for (const given of ['https://app.example', 'http://localhost:3000']) {
        expect(taken(gate.judge('POST', [BOTH, origin(given)]))[0]).toBe('post');
        expect(taken(gate.judge('POST', [BOTH, named('origin', given)]))[0]).toBe('post');
    }
    for (const other of [
        'https://evil.example',
        'HTTPS://APP.EXAMPLE',
        'https://app.example:444',
        'http://app.example',
        'null',
        'https://app.example.evil.example',
        '',
    ]) {
        expect(refused(gate, 'POST', [BOTH, origin(other)]), other).toBe('origin');
    }
    // A gate is a value: one made from another leaves it as it was, and keeps what it was given.
    const first = new http.Gate();
    const second = first.origin('https://app.example');
    expect(refused(first, 'POST', [BOTH, origin('https://app.example')])).toBe('origin');
    expect(taken(second.judge('POST', [BOTH, origin('https://app.example')]))[0]).toBe('post');
    const stateless = second.stateless();
    expect(taken(stateless.judge('POST', [BOTH, origin('https://app.example')]))[0]).toBe('post');
    expect(refused(stateless.origin('https://b.example'), 'GET', [STREAM, ABC])).toBe('method');
    expect(refused(second, 'PUT', [])).toBe('method');
    const given = ['https://app.example'];
    const held = new http.Gate(given);
    given.push('https://evil.example');
    expect(refused(held, 'POST', [BOTH, origin('https://evil.example')])).toBe('origin');
});

test('a post accepts both JSON and a stream, and a get a stream', () => {
    const gate = new http.Gate();
    const accept = (...values: string[]): (readonly [string, string])[] =>
        values.map((value) => named('Accept', value));
    for (const taking of [
        accept('text/event-stream,application/json'),
        accept('application/json', 'text/event-stream'),
        accept('*/*'),
        accept('application/*, text/*'),
        accept('text/html, application/json, text/event-stream'),
        accept('application/json;q=0.5, text/event-stream;q=1'),
        accept('application/json;q=0.1, text/event-stream;q=1.0'),
        accept('APPLICATION/JSON , TEXT/EVENT-STREAM'),
        accept('*/*;q=0, application/json, text/event-stream'),
    ]) {
        expect(taken(gate.judge('POST', taking))[0], String(taking)).toBe('post');
    }
    for (const lacking of [
        accept('text/event-stream'),
        accept('application/json'),
        accept('*/*;q=0'),
        accept('*/*;q=0.0'),
        accept('*/*;q=00'),
        accept(''),
        accept('application/*'),
        accept('text/*'),
        accept('*/json, */event-stream'),
        accept('application/json, text/event-stream;q=0.000'),
        accept('application/json;q=0, text/event-stream'),
        accept('application/json;q=0., text/event-stream'),
        accept('application/jsonx, text/event-stream'),
        accept('application/json, text/event-streams'),
        accept('application json text/event-stream'),
        [],
    ]) {
        expect(refused(gate, 'POST', lacking), String(lacking)).toBe('not_acceptable');
    }
    for (const taking of [accept('text/event-stream'), accept('*/*'), accept('text/*')]) {
        expect(taken(gate.judge('GET', [...taking, ABC]))[0]).toBe('listen');
    }
    for (const lacking of [accept('application/json'), accept('application/*'), []]) {
        expect(refused(gate, 'GET', [...lacking, ABC])).toBe('not_acceptable');
    }
    // A delete is answered with nothing, so it accepts whatever it says.
    expect(taken(gate.judge('DELETE', [...accept('image/png;q=0'), ABC]))[0]).toBe('end');
});

test('a revision no session speaks is an exchange of a post, and refused of any other', () => {
    const gate = new http.Gate();
    for (const revision of ['2026-07-28', 'latest', '2024-11-05', '', '2025-06-18 ']) {
        const headers = [BOTH, ABC, named('MCP-Protocol-Version', revision)];
        const entry = gate.judge('POST', headers);
        expect(taken(entry), revision).toEqual(['exchange']);
        // Whatever its body is, an exchange answers it.
        expect(http.exchangeOf(entry, '')?.version()).toBe(revision);
        for (const method of ['GET', 'DELETE']) {
            expect(refused(gate, method, headers), revision).toBe('bad_version');
        }
    }
});

test('a post whose body states its revision is an exchange', () => {
    const gate = new http.Gate();
    const post = gate.judge('POST', [BOTH, named('Mcp-Method', 'ping')]);
    const states = '{"params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"}}}';
    expect(http.exchangeOf(post, states)?.method()).toBe('ping');
    for (const body of [
        '{"params":{"_meta":{"progressToken":1}}}',
        '{"params":{"_meta":[]}}',
        '{"params":{}}',
        '{"params":[]}',
        '{}',
        '[]',
        '{',
    ]) {
        expect(http.exchangeOf(post, body), body).toBeUndefined();
    }
    const short = new Limits().bytes(states.length - 1);
    expect(http.exchangeOf(post, states, short)).toBeUndefined();
    expect(http.exchangeOf(gate.judge('GET', [STREAM, ABC]), states)).toBeUndefined();
    expect(http.exchangeOf(gate.judge('DELETE', [ABC]), states)).toBeUndefined();
});

test('a name is read from base64 where it is marked as such', () => {
    const read = (name: string): string | undefined =>
        http.Mirrored.of([named('Mcp-Name', name)]).name();
    for (const [written, name] of [
        ['us-west1', 'us-west1'],
        ['=?base64?SGVsbG8sIOS4lueVjA==?=', 'Hello, 世界'],
        ['=?base64?IHBhZGRlZCA=?=', ' padded '],
        ['=?base64?bGluZTEKbGluZTI=?=', 'line1\nline2'],
        ['=?base64?PT9iYXNlNjQ/bGl0ZXJhbD89?=', '=?base64?literal?='],
        ['=?base64?a', '=?base64?a'],
        ['a?=', 'a?='],
        ['a=?base64?YQ==?=', 'a=?base64?YQ==?='],
        ['=?BASE64?YQ==?=', '=?BASE64?YQ==?='],
        ['=?base64?YQ==?=a', '=?base64?YQ==?=a'],
    ] as const) {
        expect(read(written), written).toBe(name);
    }
    // No base64, and base64 of no UTF-8.
    expect(read('=?base64?YQ?=')).toBeUndefined();
    expect(read('=?base64?/w==?=')).toBeUndefined();
});

test('what the headers of a post say is shown nowhere it is printed', () => {
    const mirrored = http.Mirrored.of([
        named('Mcp-Method', 'ping'),
        named('Mcp-Name', 'file:///hunter2'),
    ]);
    expect(JSON.stringify(mirrored)).toBe('{"version":false,"method":true,"name":true}');
    expect(inspect(mirrored)).toBe('Mirrored { version: false, method: true, name: true }');
    const versioned = http.Mirrored.of([named('MCP-Protocol-Version', '2026-07-28')]);
    expect(JSON.stringify(versioned)).toBe('{"version":true,"method":false,"name":false}');
});

test('a session id that is not written as one is refused', () => {
    const gate = new http.Gate();
    const longest = 'a'.repeat(128);
    expect(taken(gate.judge('POST', [BOTH, named('Mcp-Session-Id', longest)]))[1]).toBe(longest);
    for (const id of [`${longest}a`, 'a b', '']) {
        for (const method of ['POST', 'GET', 'DELETE']) {
            expect(refused(gate, method, [BOTH, named('Mcp-Session-Id', id)])).toBe('bad_session');
        }
    }
});

test('the first thing wrong is what a request is refused for', () => {
    const gate = new http.Gate();
    const wrong = [
        named('MCP-Protocol-Version', '1'),
        named('Mcp-Session-Id', 'a b'),
        named('Last-Event-ID', 'x'),
    ];
    expect(refused(gate, 'PUT', [named('Origin', 'https://evil.example')])).toBe('origin');
    expect(refused(gate, 'PUT', wrong)).toBe('method');
    expect(refused(gate, 'GET', wrong)).toBe('not_acceptable');
    expect(refused(gate, 'GET', [STREAM, ...wrong])).toBe('bad_version');
    expect(refused(gate, 'GET', [STREAM, ...wrong.slice(1)])).toBe('bad_session');
    expect(refused(gate, 'GET', [STREAM, named('Last-Event-ID', 'x')])).toBe('no_session');
    expect(refused(gate, 'GET', [STREAM, ABC, named('Last-Event-ID', 'x')])).toBe('bad_event_id');
});

test('a refusal is answered with its status and a JSON-RPC error that names no request', () => {
    const gate = new http.Gate();
    const error = (says: string): string =>
        `{"jsonrpc":"2.0","error":{"code":-32600,"message":"${says}"},"id":null}`;
    const json = ['Content-Type', 'application/json'];
    const answered = (from: http.Gate, reason: Reason): unknown[] => {
        const answer = from.refused(new McpError(reason, 'detail'));
        return [answer.status, shown(answer.headers), answer.body];
    };
    expect(answered(gate, 'method')).toEqual([
        405,
        [json, ['Allow', 'GET, POST, DELETE']],
        error("the endpoint does not take the request's method"),
    ]);
    expect(answered(gate.stateless(), 'method')).toEqual([
        405,
        [json, ['Allow', 'POST']],
        error("the endpoint does not take the request's method"),
    ]);
    expect(answered(gate, 'origin')).toEqual([
        403,
        [json],
        error("the request's Origin is not one the gate allows"),
    ]);
    expect(answered(gate, 'not_acceptable')[0]).toBe(406);
    expect(answered(gate, 'unknown_session')).toEqual([
        404,
        [json],
        error('the request names a session that is not held'),
    ]);
    expect(answered(gate, 'no_session')).toEqual([
        400,
        [json],
        error('the request names no session'),
    ]);
    // A reason with no status of its own is the client's fault all the same.
    expect(answered(gate, 'too_large')).toEqual([
        400,
        [json],
        error('the message is longer than the limits take'),
    ]);
});

test('what a request names shows no session id', () => {
    const entry = post(new http.Gate(), named('Mcp-Session-Id', 'hunter2'));
    const { named: held } = entry;
    expect(held.required().expose()).toBe('hunter2');
    expect(JSON.stringify(held)).toBe('{"named":true}');
    expect(inspect(held)).toBe('Named { named: true, stated: undefined }');
    expect(inspect(entry, { depth: 9 })).not.toContain('hunter2');
    const none = post(new http.Gate(), named('MCP-Protocol-Version', '2025-06-18'));
    expect(JSON.stringify(none.named)).toBe('{"named":false,"stated":"2025-06-18"}');
    expect(none.named.session()).toBeUndefined();
    expect(refusal(() => none.named.required())).toEqual(['no_session', undefined]);
});

test('a body begins a session where it is one initialize, with an id', () => {
    expect(http.begins(hello('2025-11-25'))).toBe(true);
    expect(http.begins(request('"a"', 'initialize'))).toBe(true);
    expect(http.begins(request('0', 'initialize', '{}'))).toBe(true);
    for (const body of [
        `[${request('0', 'initialize', '{}')}]`,
        notice('initialize'),
        '{"jsonrpc":"2.0","id":0,"result":{}}',
        request('0', 'ping'),
        request('0', 'initialized'),
        '{',
        '',
        '1',
    ]) {
        expect(http.begins(body), body).toBe(false);
    }
    const body = request('0', 'initialize');
    expect(body).toHaveLength(46);
    expect(http.begins(body, new Limits().bytes(46))).toBe(true);
    expect(http.begins(body, new Limits().bytes(45))).toBe(false);
});

test('each answer has its status and its headers', () => {
    expect(http.accepted()).toEqual({ status: 202, headers: [], body: '' });
    expect(http.ended()).toEqual({ status: 200, headers: [], body: '' });
    const id = http.SessionId.read('abc');
    const plain = http.answered('{}');
    expect([plain.status, shown(plain.headers), plain.body]).toEqual([
        200,
        [['Content-Type', 'application/json']],
        '{}',
    ]);
    const began = http.answered('{"a":1}', id);
    expect([began.status, shown(began.headers), began.body]).toEqual([
        200,
        [
            ['Content-Type', 'application/json'],
            ['Mcp-Session-Id', 'abc'],
        ],
        '{"a":1}',
    ]);
    expect(shown(http.streaming())).toEqual([
        ['Content-Type', 'text/event-stream'],
        ['Cache-Control', 'no-cache'],
        ['X-Accel-Buffering', 'no'],
    ]);
    expect(shown(http.streaming(id))).toEqual([
        ['Content-Type', 'text/event-stream'],
        ['Mcp-Session-Id', 'abc'],
        ['Cache-Control', 'no-cache'],
        ['X-Accel-Buffering', 'no'],
    ]);
    const exchanged = http.replied(404, '{}');
    expect([exchanged.status, shown(exchanged.headers), exchanged.body]).toEqual([
        404,
        [['Content-Type', 'application/json']],
        '{}',
    ]);
    expect(http.event('{}')).toBe('data: {}\n\n');
    // An answer that names a session shows it nowhere it is printed.
    const secret = http.answered('{}', http.SessionId.read('hunter2'));
    expect(`${inspect(secret, { depth: 9 })} ${JSON.stringify(secret)}`).not.toContain('hunter2');
    expect([http.SESSION_HEADER, http.VERSION_HEADER, http.EVENT_STREAM]).toEqual([
        'Mcp-Session-Id',
        'MCP-Protocol-Version',
        'text/event-stream',
    ]);
});
