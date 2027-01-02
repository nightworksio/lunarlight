// A session on a transport of lines, which has no headers and serves clients of both kinds.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import {
    Asked,
    Content,
    type Outcome,
    Reply,
    type Server,
    Session,
    ToolResult,
    stdio,
} from '../src/index.ts';
import {
    acme,
    failure,
    hello,
    invalidParams,
    invalidRequest,
    notice,
    ready,
    request,
    result,
    said,
    shown,
} from './acme.ts';

const WHO =
    '"_meta":{"io.modelcontextprotocol/serverInfo":' +
    '{"name":"acme","title":"Acme","version":"1.0.0"}}';
const NAMED = '"name":"echo"';
const BUSY = 'Too many requests in flight';

/** What a tool gives that says `said`. */
function gave(said: string): Outcome {
    return { tool: new ToolResult([Content.text(said)]) };
}

/** The request `id` of `method` with the members `params`, which states `revision`. */
function alone(id: string, method: string, params = '', revision = '2026-07-28'): string {
    const meta =
        `"_meta":{"progressToken":${id},"io.modelcontextprotocol/protocolVersion":"${revision}",` +
        '"io.modelcontextprotocol/clientCapabilities":{}}';
    return request(id, method, `{${params === '' ? '' : `${params},`}${meta}}`);
}

/** The answer in `2026-07-28` to the request `id` that a tool said `text`. */
function told(id: string, text: string): string {
    const content = `"content":[{"type":"text","text":"${text}"}]`;
    return result(id, `{"resultType":"complete",${content},${WHO}}`);
}

test('a request that states its revision is answered with no session', () => {
    const server = acme();
    const session = Session.onLines();
    expect(shown(session.receive(server, alone('1', 'tools/call', NAMED)))).toEqual([
        { ticket: 1, progress: true, ask: { kind: 'tool', name: 'echo', arguments: '{}' } },
    ]);
    expect([session.phase(), session.pending()]).toEqual(['new', 1]);
    expect(session.progress(1, 1)).toContain('"progressToken":1,"progress":1');
    expect(session.answer(server, 1, gave('a'))).toBe(told('1', 'a'));
    // The ping is of the revisions before it.
    expect(said(session, server, alone('2', 'ping'))).toBe(
        failure('2', -32_601, 'Method not found'),
    );
    expect(said(session, server, alone('3', 'server/discover'))).toContain(
        '"supportedVersions":["2026-07-28","2025-11-25","2025-06-18","2025-03-26"]',
    );
    expect(session.phase()).toBe('new');
});

test('a request that states no revision is of the session once there is one', () => {
    const server = acme();
    const session = Session.onLines();
    expect(said(session, server, request('1', 'ping'))).toBe(result('1', '{}'));
    for (const method of ['tools/list', 'server/discover', 'nope']) {
        expect(said(session, server, request('2', method, '{}'))).toBe(invalidParams('2'));
    }
    said(session, server, hello('2025-06-18'));
    expect(session.phase()).toBe('greeted');
    expect(said(session, server, request('3', 'prompts/list'))).toContain(
        '"result":{"prompts":[{"name":"review"',
    );
    expect(said(session, server, request('4', 'nope'))).toBe(
        failure('4', -32_601, 'Method not found'),
    );
    // No session has this one, so it is asked by itself or not at all.
    expect(said(session, server, request('5', 'server/discover'))).toBe(invalidParams('5'));
});

test('both kinds are served at once, each answered as its own revision has it', () => {
    const server = acme();
    const session = Session.onLines();
    session.receive(server, alone('1', 'tools/call', NAMED));
    // The handshake is of the session, whatever its `_meta` states.
    const greeting = hello('2025-11-25').replace(
        '"capabilities"',
        '"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28"},"capabilities"',
    );
    expect(said(session, server, greeting)).toContain('"protocolVersion":"2025-11-25"');
    session.receive(server, request('2', 'tools/call', `{${NAMED}}`));
    // An id is one of the two at a time.
    expect(said(session, server, alone('2', 'tools/call', NAMED))).toBe(invalidRequest('2'));
    expect(session.answer(server, 2, gave('b'))).toBe(
        result('2', '{"content":[{"type":"text","text":"b"}]}'),
    );
    expect(session.answer(server, 1, gave('a'))).toBe(told('1', 'a'));
    expect(session.revision()).toBe('2025-11-25');
});

test('a request by itself is cancelled by its id', () => {
    const session = Session.onLines();
    session.receive(acme(), alone('1', 'tools/call', NAMED));
    const cancel = notice('notifications/cancelled', '{"requestId":1}');
    expect(shown(session.receive(acme(), cancel))).toEqual([{ cancelled: 1 }]);
    expect(session.pending()).toBe(0);
});

test('as many are held as the limits take, and one more is an internal error', () => {
    const server = acme();
    const session = Session.onLines();
    session.receive(server, alone('1', 'tools/call', NAMED));
    session.receive(server, alone('2', 'tools/call', NAMED));
    expect(said(session, server, alone('3', 'tools/call', NAMED))).toBe(
        failure('3', -32_603, BUSY),
    );
    said(session, server, hello('2025-11-25'));
    expect(said(session, server, request('4', 'tools/call', `{${NAMED}}`))).toBe(
        failure('4', -32_000, BUSY),
    );
});

test('a request that states its revision is none of a batch', () => {
    const server = acme();
    const session = Session.onLines();
    said(session, server, hello('2025-03-26'));
    const batch = `[${alone('1', 'tools/list')},${request('2', 'ping')}]`;
    expect(said(session, server, batch)).toBe(`[${invalidRequest('1')},${result('2', '{}')}]`);
});

test('a session behind headers answers no request by itself', () => {
    const server = acme();
    const list = alone('1', 'tools/list');
    expect(said(new Session(), server, list)).toBe(invalidRequest('1'));
    const begun = ready();
    expect(said(begun, server, alone('2', 'server/discover'))).toBe(
        failure('2', -32_601, 'Method not found'),
    );
    expect(said(begun, server, list)).not.toContain('resultType');
});

/** What a program that serves `server` on its lines writes for `input`, a few bytes at a time. */
function served(server: Server, input: string): string {
    const session = Session.onLines();
    const lines = new stdio.Lines();
    const bytes = utf8(input);
    let output = '';
    for (let at = 0; at < bytes.length; at += 7) {
        for (const line of lines.feed(bytes.subarray(at, at + 7))) {
            const steps = typeof line === 'string' ? session.receive(server, line) : [];
            for (const step of steps) {
                if (step instanceof Reply) {
                    output += stdio.line(step.message());
                } else if (step instanceof Asked) {
                    output += stdio.line(session.answer(server, step.ticket, gave('a')) ?? '');
                }
            }
        }
    }
    return output;
}

test('a program serves a client of each kind over the same lines', () => {
    const newest = [alone('1', 'server/discover'), alone('2', 'tools/call', NAMED)];
    const older = [hello('2025-11-25'), notice('notifications/initialized')];
    const call = request('3', 'tools/call', `{${NAMED}}`);
    const wrote = served(acme(), [...newest, ...older, call, ''].join('\n')).split('\n');
    expect(wrote).toHaveLength(5);
    expect(wrote[0]).toContain('"supportedVersions":["2026-07-28"');
    expect(wrote[1]).toBe(told('2', 'a'));
    expect(wrote[2]).toContain('"protocolVersion":"2025-11-25"');
    expect(wrote[3]).toBe(result('3', '{"content":[{"type":"text","text":"a"}]}'));
    expect(wrote[4]).toBe('');
});
