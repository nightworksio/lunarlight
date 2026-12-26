import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Contents, Exchange, Limits, type Opened, Server, ToolResult, http } from '../src/index.ts';
import {
    OBJECT,
    acme,
    failure,
    invalidParams,
    invalidRequest,
    notice,
    refusal,
    request,
    result,
} from './acme.ts';

const META =
    '"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28",' +
    '"io.modelcontextprotocol/clientCapabilities":{}}';
const WHO =
    '"_meta":{"io.modelcontextprotocol/serverInfo":' +
    '{"name":"acme","title":"Acme","version":"1.0.0"}}';

/** What a call of the tool `echo` comes to, with `params` beside its name. */
function called(params = '', server: Server = acme()): Opened {
    const mirrored = http.Mirrored.of([
        ['MCP-Protocol-Version', '2026-07-28'],
        ['Mcp-Method', 'tools/call'],
        ['Mcp-Name', 'echo'],
    ]);
    const named = `"name":"echo"${params},${META}`;
    const message = `{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{${named}}}`;
    return Exchange.open(server, mirrored, message);
}

/** The exchange `opened` is. */
function asked(opened: Opened): Exchange {
    if (opened.kind !== 'ask') {
        throw new Error('nothing was asked');
    }
    return opened.exchange;
}

test('a call asks the application, and is answered as often as it is', () => {
    const exchange = asked(called());
    expect(exchange.ask()).toEqual({ kind: 'tool', name: 'echo', arguments: '{}' });
    expect(exchange.wantsProgress()).toBe(false);
    expect(exchange.progress(1)).toBeUndefined();
    const given = { tool: new ToolResult([]) };
    const reply = result('1', `{"resultType":"complete","content":[],${WHO}}`);
    expect(exchange.answer(acme(), given)).toBe(reply);
    expect(exchange.answer(acme(), given)).toBe(reply);
    expect(refusal(() => exchange.answer(acme(), 'not_found'))).toEqual(['mismatched', undefined]);
});

test('a time a list may be kept is a whole number of milliseconds no host counts wrong', () => {
    const kept = (milliseconds: number): number => acme().freshFor(milliseconds).fresh();
    expect([1500, 1.9, 0, -1, NaN, -Infinity].map(kept)).toEqual([1500, 1, 0, 0, 0, 0]);
    expect([2 ** 53, Infinity].map(kept)).toEqual([2 ** 53 - 1, 2 ** 53 - 1]);
});

test('a message longer than the limits is refused as no request', () => {
    const opened = called('', acme(new Limits().bytes(100)));
    expect(opened.kind === 'reply' ? [opened.status, opened.reply.message()] : []).toEqual([
        400,
        '{"jsonrpc":"2.0","error":{"code":-32600,"message":"Invalid Request"},"id":null}',
    ]);
});

test('it prints nothing of a request', () => {
    const exchange = asked(called(',"arguments":{"key":"hunter2"}'));
    const shown = {
        revision: '2026-07-28',
        wantsProgress: false,
        tool: 'echo',
        argumentsBytes: 17,
    };
    expect(JSON.parse(JSON.stringify(exchange))).toEqual(shown);
    expect(inspect(exchange)).not.toContain('hunter2');
    expect(inspect(exchange)).toContain('Exchange');
});

/** What a post of `body`, whose headers say `headers`, comes to: its status and its reply. */
function posted(
    body: string,
    headers: readonly (readonly [string, string])[],
    server: Server = acme(),
): readonly [number, string] {
    const opened = Exchange.open(server, http.Mirrored.of(headers), body);
    if (opened.kind !== 'reply') {
        throw new Error(`it was not answered at once: ${opened.kind}`);
    }
    return [opened.status, opened.reply.message()];
}

const VERSION = ['MCP-Protocol-Version', '2026-07-28'] as const;

/** The headers of a request of `method`, of `name` where it has one. */
function said(method: string, name?: string): (readonly [string, string])[] {
    const named = name === undefined ? [] : [['Mcp-Name', name] as const];
    return [VERSION, ['Mcp-Method', method], ...named];
}

/** The request of `method` with the members `params`, which states what it has to. */
function stating(method: string, params = ''): string {
    return request('1', method, `{${params}${META}}`);
}

/** What the request of `method` that names nothing comes to. */
function listed(method: string, server?: Server): readonly [number, string] {
    return posted(stating(method), said(method), server);
}

const bare = (): Server => new Server({ name: 'acme', version: '1.0.0', title: 'Acme' });

test('a server is discovered with every revision it speaks', () => {
    const versions = '"supportedVersions":["2026-07-28","2025-11-25","2025-06-18","2025-03-26"]';
    const none = `{"resultType":"complete",${versions},"capabilities":{},"ttlMs":0,"cacheScope":"private",${WHO}}`;
    expect(listed('server/discover', bare())).toEqual([200, result('1', none)]);
    // A list that changes is not said to: a client is told of none.
    const kept = acme().instructions('Add.').changing().freshFor(1500).shared();
    const all = '"capabilities":{"prompts":{},"resources":{},"tools":{}},"instructions":"Add."';
    expect(listed('server/discover', kept)).toEqual([
        200,
        result(
            '1',
            `{"resultType":"complete",${versions},${all},"ttlMs":1500,"cacheScope":"public",${WHO}}`,
        ),
    ]);
});

test('a list says it is whole and how long it may be kept', () => {
    const server = bare().tool({ name: 't', input: OBJECT });
    const tools = `"tools":[{"name":"t","inputSchema":${OBJECT}}]`;
    expect(listed('tools/list', server)).toEqual([
        200,
        result('1', `{"resultType":"complete",${tools},"ttlMs":0,"cacheScope":"private",${WHO}}`),
    ]);
    expect(listed('tools/list', server.freshFor(5).shared())).toEqual([
        200,
        result('1', `{"resultType":"complete",${tools},"ttlMs":5,"cacheScope":"public",${WHO}}`),
    ]);
});

test('a method the server does not have is not found, those of a session among them', () => {
    const missing = [404, failure('1', -32_601, 'Method not found')];
    for (const method of ['initialize', 'ping', 'subscriptions/listen', 'tools/none']) {
        expect(listed(method), method).toEqual(missing);
    }
    expect(listed('tools/list', bare())).toEqual(missing);
});

test('a resource is read for its client alone, and one that is not there is invalid', () => {
    const uri = 'file:///b';
    const kept = acme().freshFor(9).shared();
    const mirrored = http.Mirrored.of(said('resources/read', uri));
    const body = stating('resources/read', `"uri":"${uri}",`);
    const exchange = asked(Exchange.open(kept, mirrored, body));
    const parts = `"contents":[{"uri":"${uri}","text":"b"}]`;
    expect(exchange.answer(kept, { resource: [Contents.text(uri, undefined, 'b')] })).toBe(
        result('1', `{"resultType":"complete",${parts},"ttlMs":0,"cacheScope":"private",${WHO}}`),
    );
    expect(exchange.answer(kept, 'not_found')).toBe(
        failure('1', -32_602, 'Resource not found', `,"data":{"uri":"${uri}"}`),
    );
    expect(exchange.answer(kept, 'failed')).toBe(failure('1', -32_603, 'Internal error'));
});

test('a client that gave a token is told how far its request has come', () => {
    const headers = said('tools/call', 'echo');
    const meta = META.replace('{', '{"progressToken":"t",');
    const body = request('1', 'tools/call', `{"name":"echo",${meta}}`);
    const exchange = asked(Exchange.open(acme(), http.Mirrored.of(headers), body));
    expect(exchange.wantsProgress()).toBe(true);
    expect(exchange.progress(1, 2, 'half')).toBe(
        notice(
            'notifications/progress',
            '{"progressToken":"t","progress":1,"total":2,"message":"half"}',
        ),
    );
    expect(refusal(() => exchange.progress(1))[0]).toBe('bad_progress');
});

test('a request states its revision and what its client can do', () => {
    const version = '"io.modelcontextprotocol/protocolVersion"';
    const can = '"io.modelcontextprotocol/clientCapabilities"';
    for (const params of [
        undefined,
        '[]',
        '{}',
        '{"_meta":1}',
        `{"_meta":{${can}:{}}}`,
        `{"_meta":{${version}:1,${can}:{}}}`,
        `{"_meta":{${version}:"2026-07-28"}}`,
        `{"_meta":{${version}:"2026-07-28",${can}:[]}}`,
    ]) {
        const body = request('1', 'tools/list', params);
        expect(posted(body, said('tools/list')), params).toEqual([400, invalidParams('1')]);
    }
});

test('a revision this server answers no request of is told those it speaks', () => {
    for (const other of ['1900-01-01', '2025-11-25']) {
        const body = stating('tools/list').replace('2026-07-28', other);
        const supported = '"supported":["2026-07-28","2025-11-25","2025-06-18","2025-03-26"]';
        const data = `,"data":{${supported},"requested":"${other}"}`;
        expect(posted(body, [['MCP-Protocol-Version', other]])).toEqual([
            400,
            failure('1', -32_022, 'Unsupported protocol version', data),
        ]);
    }
});

test('headers that do not say what the body says are refused', () => {
    const mismatch = [400, failure('1', -32_020, 'Header mismatch')];
    const method = ['Mcp-Method', 'tools/call'] as const;
    const name = ['Mcp-Name', 'echo'] as const;
    const tool = stating('tools/call', '"name":"echo",');
    const encoded = ['Mcp-Name', '=?base64?ZWNobw==?='] as const;
    const opened = Exchange.open(acme(), http.Mirrored.of([VERSION, method, encoded]), tool);
    expect(asked(opened).ask()).toEqual({ kind: 'tool', name: 'echo', arguments: '{}' });
    for (const headers of [
        [method, name],
        [['MCP-Protocol-Version', '2025-11-25'] as const, method, name],
        [VERSION, name],
        [VERSION, ['Mcp-Method', 'tools/list'] as const, name],
        [VERSION, method],
        [VERSION, method, ['Mcp-Name', 'sub'] as const],
    ]) {
        expect(posted(tool, headers), String(headers)).toEqual(mismatch);
    }
    const read = stating('resources/read', '"uri":"file:///a",');
    expect(posted(read, said('resources/read', 'echo'))).toEqual(mismatch);
    const prompt = stating('prompts/get', '"name":"review",');
    expect(posted(prompt, said('prompts/get', 'echo'))).toEqual(mismatch);
    // A request that names nothing is off its parameters, whatever a header says.
    const nameless = stating('tools/call', '"name":1,');
    expect(posted(nameless, said('tools/call', 'echo'))).toEqual([400, invalidParams('1')]);
});

test('what is no request is refused, and a notification is passed over', () => {
    const headers = said('tools/list');
    const refused = (body: string): readonly [number, string] => posted(body, headers);
    expect(refused('{')).toEqual([400, failure('null', -32_700, 'Parse error')]);
    expect(refused('[]')).toEqual([400, invalidRequest('null')]);
    expect(refused(`[${stating('tools/list')}]`)).toEqual([400, invalidRequest('null')]);
    // A reply is no request, and this revision takes none.
    expect(refused('{"jsonrpc":"2.0","id":3,"result":{}}')[0]).toBe(400);
    const old = '{"id":3,"method":"tools/list","params":[]}';
    expect(refused(old)).toEqual([400, invalidRequest('3')]);
    for (const id of ['null', '1.5']) {
        const body = stating('tools/list').replace('"id":1', `"id":${id}`);
        expect(refused(body), id).toEqual([400, invalidRequest('null')]);
    }
    const passed = Exchange.open(
        acme(),
        http.Mirrored.of(headers),
        notice('notifications/cancelled'),
    );
    expect(passed).toEqual({ kind: 'passed' });
});
