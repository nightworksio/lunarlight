import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import {
    Asked,
    Content,
    LISTS,
    Limits,
    type Outcome,
    REVISIONS,
    Reply,
    Server,
    Session,
    ToolResult,
} from '../src/index.ts';
import {
    acme,
    failure,
    hello,
    invalidParams,
    invalidRequest,
    notice,
    ready,
    refusal,
    request,
    result,
    said,
    shown,
} from './acme.ts';

const PARSE_ERROR = failure('null', -32_700, 'Parse error');
const GREETING =
    '"capabilities":{"prompts":{},"resources":{},"tools":{}},' +
    '"serverInfo":{"name":"acme","title":"Acme","version":"1.0.0"}';
const A: Outcome = { tool: new ToolResult([Content.text('a')]) };
const ECHO = '{"name":"echo"}';

test('a session is new, then greeted, then ready', () => {
    const server = acme();
    const session = new Session();
    expect([session.phase(), session.revision(), session.pending()]).toEqual([
        'new',
        '2025-11-25',
        0,
    ]);
    expect(said(session, server, request('"p"', 'ping'))).toBe(result('"p"', '{}'));
    expect(said(session, server, request('1', 'tools/list', '{}'))).toBe(invalidRequest('1'));
    expect(said(session, server, request('2', 'nope', '{}'))).toBe(invalidRequest('2'));
    expect(said(session, server, notice('notifications/initialized'))).toEqual([]);
    expect(session.phase()).toBe('new');
    expect(said(session, server, hello('2025-06-18'))).toBe(
        result('0', `{"protocolVersion":"2025-06-18",${GREETING}}`),
    );
    expect([session.phase(), session.revision()]).toEqual(['greeted', '2025-06-18']);
    expect(said(session, server, hello('2025-11-25', '3'))).toBe(invalidRequest('3'));
    expect([session.phase(), session.revision()]).toEqual(['greeted', '2025-06-18']);
    expect(said(session, server, request('4', 'tools/list', '{"cursor":"2"}'))).toBe(
        result('4', '{"tools":[{"name":"third","inputSchema":{"type":"object"}}]}'),
    );
    expect(said(session, server, notice('notifications/initialized'))).toEqual([]);
    expect(session.phase()).toBe('ready');
    expect(said(session, server, notice('notifications/initialized'))).toEqual([]);
    expect(session.phase()).toBe('ready');
    expect(said(session, server, request('5', 'ping', '{}'))).toBe(result('5', '{}'));
});

test('a revision that is not spoken is answered with the newest', () => {
    for (const [asked, settled] of [
        ['2024-11-05', '2025-11-25'],
        ['2025-03-26', '2025-03-26'],
        ['2025-11-25', '2025-11-25'],
    ] as const) {
        const session = new Session();
        const greeting = said(session, acme(), hello(asked));
        expect(greeting).toContain(`{"protocolVersion":"${settled}","capabilities"`);
        expect(session.revision()).toBe(settled);
    }
    // The oldest revision has no title.
    expect(said(new Session(), acme(), hello('2025-03-26'))).toContain(
        '"serverInfo":{"name":"acme","version":"1.0.0"}',
    );
});

test('initialize says who asks', () => {
    const server = acme();
    const session = new Session();
    const client = '"clientInfo":{"name":"c","version":"1"}';
    for (const params of [
        undefined,
        '[1]',
        `{"capabilities":{},${client}}`,
        `{"protocolVersion":1,"capabilities":{},${client}}`,
        `{"protocolVersion":"2025-11-25",${client}}`,
        `{"protocolVersion":"2025-11-25","capabilities":[],${client}}`,
        '{"protocolVersion":"2025-11-25","capabilities":{}}',
        '{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"version":"1"}}',
        '{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"c"}}',
        '{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"c","version":1}}',
        '{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":1,"version":"1"}}',
        '{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":["c","1"]}',
    ]) {
        expect(said(session, server, request('0', 'initialize', params)), params).toBe(
            invalidParams('0'),
        );
        expect(session.phase()).toBe('new');
        expect(session.revision()).toBe('2025-11-25');
    }
    // One with no id asks nothing, and begins nothing.
    const unasked = hello('2025-03-26').replace('"id":0,', '');
    expect(said(session, server, unasked)).toEqual([]);
    expect([session.phase(), session.revision()]).toEqual(['new', '2025-11-25']);
});

test('a greeting names what the server offers, and that its lists change', () => {
    const bare = new Server({ name: 'acme', version: '1.0.0' });
    const greeted = (server: Server): unknown => said(new Session(), server, hello('2025-11-25'));
    const info = '"serverInfo":{"name":"acme","version":"1.0.0"}';
    expect(greeted(bare)).toBe(
        result('0', `{"protocolVersion":"2025-11-25","capabilities":{},${info}}`),
    );
    const changed = '{"listChanged":true}';
    expect(greeted(bare.changing().instructions('Be kind.'))).toBe(
        result(
            '0',
            `{"protocolVersion":"2025-11-25","capabilities":{"prompts":${changed},` +
                `"resources":${changed},"tools":${changed}},${info},"instructions":"Be kind."}`,
        ),
    );
    const object = '{"type":"object"}';
    for (const [server, offered] of [
        [bare.tool({ name: 'a', input: object }), '{"tools":{}}'],
        [bare.resource({ uri: 'a:b', name: 'a' }), '{"resources":{}}'],
        [bare.template({ uri: 'a:b', name: 'a' }), '{"resources":{}}'],
        [bare.prompt({ name: 'a' }), '{"prompts":{}}'],
    ] as const) {
        expect(greeted(server)).toBe(
            result('0', `{"protocolVersion":"2025-11-25","capabilities":${offered},${info}}`),
        );
    }
});

test('what a server does not offer is no method of it', () => {
    const none = failure('1', -32_601, 'Method not found');
    const bare = new Server({ name: 'acme', version: '1.0.0' });
    const object = '{"type":"object"}';
    const methods = [
        'tools/list',
        'tools/call',
        'resources/list',
        'resources/templates/list',
        'resources/read',
        'prompts/list',
        'prompts/get',
    ];
    const found = (server: Server): boolean[] =>
        methods.map((method) => said(ready(), server, request('1', method, '{}')) !== none);
    expect(found(bare)).toEqual([false, false, false, false, false, false, false]);
    expect(found(bare.tool({ name: 'a', input: object }))).toEqual([
        true,
        true,
        false,
        false,
        false,
        false,
        false,
    ]);
    const resources = [false, false, true, true, true, false, false];
    expect(found(bare.resource({ uri: 'a:b', name: 'a' }))).toEqual(resources);
    expect(found(bare.template({ uri: 'a:b', name: 'a' }))).toEqual(resources);
    expect(found(bare.prompt({ name: 'a' }))).toEqual([
        false,
        false,
        false,
        false,
        false,
        true,
        true,
    ]);
    expect(found(bare.changing())).toEqual([true, true, true, true, true, true, true]);
    expect(said(ready(), acme(), request('1', 'nope', '{}'))).toBe(none);
    expect(said(ready(), bare.changing(), request('1', 'tools/list'))).toBe(
        result('1', '{"tools":[]}'),
    );
});

test('what is no request is refused by its id', () => {
    const server = acme();
    const session = ready();
    for (const [message, reply] of [
        ['{', PARSE_ERROR],
        ['', PARSE_ERROR],
        ['{"jsonrpc":"2.0","id":1,"id":2,"method":"ping"}', invalidRequest('null')],
        [`${'['.repeat(129)}${']'.repeat(129)}`, invalidRequest('null')],
        ['[]', invalidRequest('null')],
        ['1', invalidRequest('null')],
        ['{"jsonrpc":"2.0","id":3}', invalidRequest('3')],
        ['{"jsonrpc":"2.0","id":"x"}', invalidRequest('"x"')],
        ['{"jsonrpc":"2.0","id":1.5}', invalidRequest('null')],
        [request('null', 'ping'), invalidRequest('null')],
        [request('1.5', 'ping'), invalidRequest('null')],
        [request('1e2', 'ping'), invalidRequest('null')],
        [request('-7', 'ping'), result('-7', '{}')],
        [request('""', 'ping'), result('""', '{}')],
        ['{"method":"ping","params":[],"id":1}', invalidRequest('1')],
        ['{"method":"ping","params":[],"id":1.5}', invalidRequest('null')],
        [request('1', 'nope', '{}'), failure('1', -32_601, 'Method not found')],
        [request('1', 'tools/list', '[]'), invalidParams('1')],
    ] as const) {
        expect(said(session, server, message), message).toBe(reply);
    }
    expect(session.pending()).toBe(0);
});

test('a message longer than the limits is no request', () => {
    const server = new Server({ name: 'acme', version: '1.0.0' }, new Limits().bytes(40));
    const ping = request('1', 'ping');
    expect(ping).toHaveLength(40);
    expect(said(ready(), server, ping)).toBe(result('1', '{}'));
    expect(said(ready(), server, `${ping} `)).toBe(invalidRequest('null'));
});

test('a reply and a notification the session does not know are passed over', () => {
    const server = acme();
    const session = Session.resumed('2025-11-25', 'greeted');
    for (const message of [
        '{"jsonrpc":"2.0","result":{},"id":9}',
        '{"jsonrpc":"2.0","error":{"code":-1,"message":"no"},"id":9}',
        // An answer that is neither of the two alone is still a reply, and is not answered.
        '{"jsonrpc":"2.0","result":{},"error":{"code":-1,"message":"no"},"id":9}',
        '{"jsonrpc":"2.0","result":{}}',
        '{"jsonrpc":"2.0","error":1,"id":9}',
        notice('notifications/nope'),
        notice('tools/list'),
        notice('notifications/cancelled', '{"requestId":9}'),
        notice('notifications/cancelled', '{"requestId":true}'),
        notice('notifications/cancelled'),
        '{"method":"notifications/initialized","params":[],"id":null}',
    ]) {
        expect(said(session, server, message), message).toEqual([]);
        expect(session.phase()).toBe('greeted');
    }
    // What has a method is no reply, whatever else it holds.
    expect(said(session, server, '{"jsonrpc":"2.0","method":1,"result":{},"id":9}')).toBe(
        invalidRequest('9'),
    );
});

test('a batch is answered as one in 2025-03-26 and refused after it', () => {
    const server = acme();
    const pings = (count: number): string =>
        `[${Array.from({ length: count }, (_, at) => request(String(at + 1), 'ping', '{}')).join(',')}]`;
    const session = ready('2025-03-26');
    expect(said(session, server, pings(2))).toBe(`[${result('1', '{}')},${result('2', '{}')}]`);
    expect(said(session, server, pings(3))).toBe(
        `[${result('1', '{}')},${result('2', '{}')},${result('3', '{}')}]`,
    );
    expect(said(session, server, pings(4))).toBe(invalidRequest('null'));
    const initialized = notice('notifications/initialized');
    expect(said(session, server, `[${initialized},${initialized}]`)).toEqual([]);
    expect(said(session, server, `[1,${hello('2025-03-26')},${request('5', 'ping', '{}')}]`)).toBe(
        `[${invalidRequest('null')},${invalidRequest('0')},${result('5', '{}')}]`,
    );
    for (const revision of ['2025-06-18', '2025-11-25'] as const) {
        expect(said(ready(revision), server, pings(2))).toBe(invalidRequest('null'));
    }
    // Before it is greeted a session speaks no revision yet, and takes no batch.
    expect(said(Session.resumed('2025-03-26', 'new'), server, pings(2))).toBe(
        invalidRequest('null'),
    );
    expect(said(Session.resumed('2025-03-26', 'greeted'), server, pings(1))).toBe(
        `[${result('1', '{}')}]`,
    );
});

test('a batch is written once the last of its questions is answered', () => {
    const server = acme();
    const session = ready('2025-03-26');
    const call = (id: string): string => request(id, 'tools/call', ECHO);
    const ask = { kind: 'tool', name: 'echo', arguments: '{}' };
    // The batch takes a number of its own, so its first question is the second ticket.
    expect(
        shown(session.receive(server, `[${call('1')},${request('2', 'ping')},${call('3')}]`)),
    ).toEqual([
        { ticket: 2, progress: false, ask },
        { ticket: 3, progress: false, ask },
    ]);
    expect(session.pending()).toBe(2);
    expect(session.answer(server, 3, A)).toBeUndefined();
    expect(said(session, server, request('9', 'ping'))).toBe(result('9', '{}'));
    const text = '{"content":[{"type":"text","text":"a"}]}';
    expect(session.answer(server, 2, A)).toBe(
        `[${result('2', '{}')},${result('3', text)},${result('1', text)}]`,
    );
    expect(session.pending()).toBe(0);
    // A question outside a batch is answered by itself, at once.
    expect(shown(session.receive(server, call('4')))).toEqual([
        { ticket: 4, progress: false, ask },
    ]);
    expect(session.answer(server, 4, A)).toBe(result('4', text));
});

test('a batch is written while a question of another batch, or of none, is open', () => {
    const server = acme();
    const session = ready('2025-03-26');
    const call = (id: string): string => request(id, 'tools/call', ECHO);
    const text = '{"content":[{"type":"text","text":"a"}]}';
    // Each batch takes a number before its questions do.
    session.receive(server, `[${call('1')}]`);
    session.receive(server, `[${call('2')},${request('3', 'ping')}]`);
    expect(session.pending()).toBe(2);
    expect(session.answer(server, 2, A)).toBe(`[${result('1', text)}]`);
    session.receive(server, call('4'));
    expect(session.pending()).toBe(2);
    expect(session.answer(server, 4, A)).toBe(`[${result('3', '{}')},${result('2', text)}]`);
    expect(session.answer(server, 5, A)).toBe(result('4', text));
});

test('a cancelled question is answered no more, and a batch is written without it', () => {
    const server = acme();
    const session = ready('2025-03-26');
    const call = (id: string): string => request(id, 'tools/call', ECHO);
    const cancel = (id: string): string =>
        notice('notifications/cancelled', `{"requestId":${id},"reason":"late"}`);
    const ask = { kind: 'tool', name: 'echo', arguments: '{}' };

    expect(shown(session.receive(server, call('"a"')))).toEqual([
        { ticket: 1, progress: false, ask },
    ]);
    // An id is told from another as JSON writes it: the number is not the string.
    expect(said(session, server, cancel('1'))).toEqual([]);
    expect(said(session, server, cancel('"b"'))).toEqual([]);
    // Another notification that names a request cancels nothing.
    for (const method of ['notifications/progress', 'notifications/initialized']) {
        expect(said(session, server, notice(method, '{"requestId":"a"}')), method).toEqual([]);
    }
    expect(session.pending()).toBe(1);
    expect(said(session, server, cancel('"a"'))).toEqual({ cancelled: 1 });
    expect(session.pending()).toBe(0);
    expect(refusal(() => session.answer(server, 1, A))).toEqual(['unasked', undefined]);
    expect(said(session, server, cancel('"a"'))).toEqual([]);

    expect(shown(session.receive(server, `[${call('5')},${request('6', 'ping')}]`))).toEqual([
        { ticket: 3, progress: false, ask },
    ]);
    expect(shown(session.receive(server, cancel('5')))).toEqual([
        { cancelled: 3 },
        `[${result('6', '{}')}]`,
    ]);
    expect(shown(session.receive(server, `[${call('7')}]`))).toEqual([
        { ticket: 5, progress: false, ask },
    ]);
    expect(shown(session.receive(server, cancel('7')))).toEqual([{ cancelled: 5 }]);
    expect(
        shown(
            session.receive(server, `[${call('8')},${cancel('8')},${request('9', 'ping', '{}')}]`),
        ),
    ).toEqual([{ ticket: 7, progress: false, ask }, { cancelled: 7 }, `[${result('9', '{}')}]`]);
    expect(session.pending()).toBe(0);
    // A batch is written once, after the last of its messages is read.
    const mixed = `[${request('1', 'ping')},${call('2')},${cancel('2')}]`;
    expect(shown(session.receive(server, mixed))).toEqual([
        { ticket: 9, progress: false, ask },
        { cancelled: 9 },
        `[${result('1', '{}')}]`,
    ]);

    // Of two questions held, the one named is cancelled and the other stays.
    session.receive(server, call('10'));
    session.receive(server, call('11'));
    expect(said(session, server, cancel('11'))).toEqual({ cancelled: 11 });
    expect(session.answer(server, 10, A)).toBe(
        result('10', '{"content":[{"type":"text","text":"a"}]}'),
    );
});

test('a session holds as many questions as the limits take, each id once', () => {
    const server = acme();
    const session = ready();
    const call = (id: string): string => request(id, 'tools/call', ECHO);
    const ask = { kind: 'tool', name: 'echo', arguments: '{}' };
    expect(shown(session.receive(server, call('1')))).toEqual([
        { ticket: 1, progress: false, ask },
    ]);
    expect(said(session, server, call('1'))).toBe(invalidRequest('1'));
    expect(said(session, server, request('1', 'ping'))).toBe(invalidRequest('1'));
    expect(shown(session.receive(server, call('"1"')))).toEqual([
        { ticket: 2, progress: false, ask },
    ]);
    expect(session.pending()).toBe(2);
    expect(said(session, server, call('3'))).toBe(
        failure('3', -32_000, 'Too many requests in flight'),
    );
    expect(said(session, server, request('3', 'ping'))).toBe(result('3', '{}'));
    expect(session.answer(server, 1, A)).toBe(
        result('1', '{"content":[{"type":"text","text":"a"}]}'),
    );
    // What was refused took no ticket.
    expect(shown(session.receive(server, call('1')))).toEqual([
        { ticket: 3, progress: false, ask },
    ]);
    expect(session.pending()).toBe(2);
    // A resource and a prompt are held to the same bound.
    expect(said(session, server, request('4', 'resources/read', '{"uri":"a:b"}'))).toBe(
        failure('4', -32_000, 'Too many requests in flight'),
    );
    const get = '{"name":"review","arguments":{"code":"fn"}}';
    expect(said(session, server, request('4', 'prompts/get', get))).toBe(
        failure('4', -32_000, 'Too many requests in flight'),
    );
    expect(said(ready(), acme(new Limits().pending(0)), call('1'))).toBe(
        failure('1', -32_000, 'Too many requests in flight'),
    );
});

test('progress is written by the client’s own word for it, and rises', () => {
    const server = acme();
    const session = ready();
    const call = (id: string, meta: string): string =>
        request(id, 'tools/call', `{"name":"echo","_meta":${meta}}`);
    const progress = (params: string): string => notice('notifications/progress', `{${params}}`);
    const ask = { kind: 'tool', name: 'echo', arguments: '{}' };

    expect(shown(session.receive(server, call('1', '{"progressToken":"t"}')))).toEqual([
        { ticket: 1, progress: true, ask },
    ]);
    expect(session.progress(1, 0.5, 1, 'half')).toBe(
        progress('"progressToken":"t","progress":0.5,"total":1,"message":"half"'),
    );
    expect(refusal(() => session.progress(1, 0.5))).toEqual(['bad_progress', undefined]);
    expect(refusal(() => session.progress(1, 0.25))).toEqual(['bad_progress', undefined]);
    expect(session.progress(1, 0.75)).toBe(progress('"progressToken":"t","progress":0.75'));
    expect(session.progress(1, 50, 100)).toBe(
        progress('"progressToken":"t","progress":50,"total":100'),
    );
    expect(session.progress(1, 51, undefined, '')).toBe(
        progress('"progressToken":"t","progress":51,"message":""'),
    );
    expect(session.progress(1, 52, 0)).toBe(
        progress('"progressToken":"t","progress":52,"total":0'),
    );
    expect(refusal(() => session.progress(2, 1))).toEqual(['unasked', undefined]);

    expect(shown(session.receive(server, call('2', '{"progressToken":-7}')))).toEqual([
        { ticket: 2, progress: true, ask },
    ]);
    expect(session.progress(2, -1)).toBe(progress('"progressToken":-7,"progress":-1'));
    // Each question rises by itself.
    expect(session.progress(1, 53)).toBe(progress('"progressToken":"t","progress":53'));
    expect(session.answer(server, 2, A)).toContain('"id":2');
    expect(refusal(() => session.progress(2, 2))).toEqual(['unasked', undefined]);

    // A question whose client asked for none is told nothing, and is still held to rise.
    expect(shown(session.receive(server, call('3', '{}')))).toEqual([
        { ticket: 3, progress: false, ask },
    ]);
    expect(session.progress(3, 1)).toBeUndefined();
    expect(refusal(() => session.progress(3, 1))).toEqual(['bad_progress', undefined]);
    expect(session.progress(3, 2)).toBeUndefined();
});

test('progress and a total are finite numbers', () => {
    const server = acme();
    const session = ready();
    session.receive(
        server,
        request('1', 'tools/call', '{"name":"echo","_meta":{"progressToken":1}}'),
    );
    const bad = ['bad_progress', undefined];
    for (const none of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
        expect(refusal(() => session.progress(1, none))).toEqual(bad);
        expect(refusal(() => session.progress(1, 1, none))).toEqual(bad);
    }
    // A refusal moved nothing: the first is still to come.
    expect(session.progress(1, 1, 2)).toBe(
        notice('notifications/progress', '{"progressToken":1,"progress":1,"total":2}'),
    );
    // A total that is none leaves the progress where it was.
    expect(refusal(() => session.progress(1, 5, Number.NaN))).toEqual(bad);
    expect(session.progress(1, 2)).toContain('"progress":2}');
});

test('a list that changed is told to a ready client of a server that says so', () => {
    const changing = new Server({ name: 'acme', version: '1.0.0' }).changing();
    expect(LISTS).toEqual(['tools', 'resources', 'prompts']);
    const session = new Session();
    expect(session.listChanged(changing, 'tools')).toBeUndefined();
    session.receive(changing, hello('2025-11-25'));
    expect(session.listChanged(changing, 'tools')).toBeUndefined();
    session.receive(changing, notice('notifications/initialized'));
    expect(LISTS.map((list) => session.listChanged(changing, list))).toEqual([
        notice('notifications/tools/list_changed'),
        notice('notifications/resources/list_changed'),
        notice('notifications/prompts/list_changed'),
    ]);
    expect(LISTS.map((list) => ready().listChanged(acme(), list))).toEqual([
        undefined,
        undefined,
        undefined,
    ]);
});

test('a session and its steps show no word of a message', () => {
    const server = acme();
    const session = ready('2025-06-18');
    expect(JSON.stringify(session)).toBe('{"phase":"ready","revision":"2025-06-18","pending":0}');
    expect(inspect(session)).toBe("Session { phase: 'ready', revision: '2025-06-18', pending: 0 }");
    const secret = 'hunter2-hunter2';
    const steps = [
        ...session.receive(
            server,
            request('1', 'tools/call', `{"name":"echo","arguments":{"é":"${secret}"}}`),
        ),
        ...session.receive(server, request('2', 'resources/read', '{"uri":"é:hunter2"}')),
    ];
    expect(session.toJSON().pending).toBe(2);
    session.answer(server, 1, 'failed');
    steps.push(
        ...session.receive(
            server,
            request(
                '3',
                'prompts/get',
                `{"name":"review","arguments":{"code":"${secret}"},"_meta":{"progressToken":"${secret}"}}`,
            ),
        ),
        ...session.receive(server, request('"hunter2"', 'ping')),
    );
    expect(JSON.stringify(steps)).toBe(
        '[{"kind":"ask","ticket":1,"wantsProgress":false,"tool":"echo","argumentsBytes":24},' +
            '{"kind":"ask","ticket":2,"wantsProgress":false,"uriBytes":10},' +
            '{"kind":"ask","ticket":3,"wantsProgress":true,"prompt":"review","arguments":1},' +
            '{"kind":"reply","bytes":44}]',
    );
    expect(inspect(steps)).not.toContain('hunter2');
    expect(inspect(steps[1])).toBe(
        "Asked { kind: 'ask', ticket: 2, wantsProgress: false, uriBytes: 10 }",
    );
    expect(inspect(steps[3])).toBe("Reply { kind: 'reply', bytes: 44 }");
    expect(steps[0]).toBeInstanceOf(Asked);
    expect(steps[3]).toBeInstanceOf(Reply);
    expect(steps.map((step) => step.kind)).toEqual(['ask', 'ask', 'ask', 'reply']);
});

test('a call is asked of the application and answered by its ticket', () => {
    const server = new Server({ name: 'weather', version: '1.0.0' }).tool({
        name: 'forecast',
        input: '{"type":"object","required":["city"]}',
    });
    const session = Session.resumed('2025-11-25', 'ready');
    const call =
        '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":' +
        '{"name":"forecast","arguments":{"city":"Utrecht"}}}';
    const [step] = session.receive(server, call);
    const asked = step instanceof Asked ? step : undefined;
    expect(asked?.ask()).toEqual({
        kind: 'tool',
        name: 'forecast',
        arguments: '{"city":"Utrecht"}',
    });

    const given = { tool: new ToolResult([Content.text('Rain.')]) };
    const reply = session.answer(server, asked?.ticket ?? 0, given);
    expect(reply).toBe(result('2', '{"content":[{"type":"text","text":"Rain."}]}'));
});

test('a session never speaks a revision that has none', () => {
    expect(REVISIONS.map((revision) => Session.resumed(revision, 'ready').revision())).toEqual([
        '2025-03-26',
        '2025-06-18',
        '2025-11-25',
        '2025-11-25',
    ]);
});
