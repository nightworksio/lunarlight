import { expect, test } from 'vitest';

import { utf8 } from '@nightworksio/lunarlight-shared';

import { assertingFormats } from '../../schema/src/formats.ts';
import {
    Content,
    Contents,
    Limits,
    type Outcome,
    Prompted,
    type Revision,
    Server,
    type Session,
    type Tool,
    ToolResult,
} from '../src/index.ts';
import {
    OBJECT,
    acme,
    failure,
    invalidParams,
    ready,
    refusal,
    request,
    result,
    said,
    shown,
} from './acme.ts';

const REVISIONS = ['2025-03-26', '2025-06-18', '2025-11-25'] as const;

/** A tool's result of the text `text`. */
function gave(text: string): ToolResult {
    return new ToolResult([Content.text(text)]);
}

/** A session that asked `add` for a sum, whose question is the first ticket. */
function adding(revision: Revision): Session {
    const session = ready(revision);
    session.receive(acme(), request('1', 'tools/call', '{"name":"add","arguments":{"a": 1}}'));
    return session;
}

test('a call asks with the arguments as the client wrote them', () => {
    const server = acme();
    const session = ready();
    const call = '{"name":"add","arguments":{ "a": 1,\t"é":"x" },"_meta":{"progressToken":7}}';
    expect(shown(session.receive(server, request('1', 'tools/call', call)))).toEqual([
        {
            ticket: 1,
            progress: true,
            ask: { kind: 'tool', name: 'add', arguments: '{ "a": 1,\t"é":"x" }' },
        },
    ]);
    expect(shown(session.receive(server, request('2', 'tools/call', '{"name":"echo"}')))).toEqual([
        { ticket: 2, progress: false, ask: { kind: 'tool', name: 'echo', arguments: '{}' } },
    ]);
});

test('a call that names no tool, or no object for its arguments, is refused', () => {
    const server = acme();
    for (const revision of REVISIONS) {
        const session = ready(revision);
        for (const params of [
            '{"name":"nope"}',
            '{"name":1}',
            '{"arguments":{}}',
            '{"name":"echo","arguments":[]}',
            '{"name":"echo","arguments":null}',
            '{"name":"echo","arguments":"{}"}',
            '{"name":"echo","_meta":1}',
            '{"name":"echo","_meta":[]}',
            '{"name":"echo","_meta":{"progressToken":1.5}}',
            '{"name":"echo","_meta":{"progressToken":true}}',
            '{"name":"echo","_meta":{"progressToken":null}}',
            '["echo"]',
            undefined,
        ]) {
            expect(said(session, server, request('1', 'tools/call', params)), params).toBe(
                invalidParams('1'),
            );
        }
        expect(session.pending()).toBe(0);
    }
});

test('arguments off the schema are the caller’s failure before 2025-11-25, and the tool’s from it', () => {
    const server = acme();
    for (const params of ['{"name":"add","arguments":{}}', '{"name":"add"}']) {
        const call = request('1', 'tools/call', params);
        expect(said(ready('2025-03-26'), server, call)).toBe(invalidParams('1'));
        expect(said(ready('2025-06-18'), server, call)).toBe(invalidParams('1'));
        expect(said(ready('2025-11-25'), server, call)).toBe(
            result(
                '1',
                '{"content":[{"type":"text","text":"The arguments do not meet the tool\'s input ' +
                    String.raw`schema at \"/a\" (required)."}],"isError":true}`,
            ),
        );
    }
    const typed = request('1', 'tools/call', '{"name":"add","arguments":{"a":"x"}}');
    expect(said(ready('2025-11-25'), server, typed)).toBe(
        result(
            '1',
            '{"content":[{"type":"text","text":"The arguments do not meet the tool\'s input ' +
                String.raw`schema at \"/a\" (type)."}],"isError":true}`,
        ),
    );
});

/** What a session of `2025-11-25` answers a call of `tool`, named `t`, with `given` with. */
function calling(tool: Omit<Tool, 'name'>, given: string): unknown {
    const server = new Server({ name: 'acme', version: '1' }).tool({ ...tool, name: 't' });
    const params = `{"name":"t","arguments":${given}}`;
    return said(ready('2025-11-25'), server, request('1', 'tools/call', params));
}

/** The tool's own failure that says its arguments are off `at`. */
function off(at: string): string {
    const text = `The arguments do not meet the tool's input schema at ${at}.`;
    return result('1', JSON.stringify({ content: [{ type: 'text', text }], isError: true }));
}

test('each place that is off is named, up to a bound', () => {
    const input = '{"type":"object","additionalProperties":{"type":"integer"}}';
    const texts = (count: number): unknown => {
        const members = Array.from({ length: count }, (_, at) => `"m${String(at)}":"x"`);
        return calling({ input }, `{${members.join(',')}}`);
    };
    const named = (count: number): string =>
        Array.from({ length: count }, (_, at) => `"/m${String(at)}" (type)`).join(', ');
    expect(texts(2)).toBe(off(named(2)));
    expect(texts(16)).toBe(off(named(16)));
    expect(texts(17)).toBe(off(`${named(16)} and elsewhere`));
});

test('a format holds a call where the tool asserts it', () => {
    const input = '{"type":"object","properties":{"mail":{"format":"email"}}}';
    const asked = (mail: string): unknown => ({
        ticket: 1,
        progress: false,
        ask: { kind: 'tool', name: 't', arguments: mail },
    });
    const wrong = '{"mail":"hunter2"}';
    expect(calling({ input }, wrong)).toEqual(asked(wrong));
    const asserting = { input, formats: assertingFormats };
    expect(calling(asserting, wrong)).toBe(off('"/mail" (format)'));
    const right = '{"mail":"ada@example.com"}';
    expect(calling(asserting, right)).toEqual(asked(right));
});

test('arguments the schema reader cannot read are refused in every revision', () => {
    const server = acme();
    // A schema reads a value within a mebibyte, and a session a message within four.
    const padded = `{"name":"echo","arguments":{"pad":"${'x'.repeat(1024 * 1024)}"}}`;
    for (const revision of REVISIONS) {
        const session = ready(revision);
        expect(said(session, server, request('1', 'tools/call', padded))).toBe(invalidParams('1'));
        expect(session.pending()).toBe(0);
    }
});

test('a tool’s result is written with its structure and its failure', () => {
    const server = acme();
    const structured = gave('3').structured('{"sum":\n3, "of": [1, 2]}');
    expect(adding('2025-11-25').answer(server, 1, { tool: structured })).toBe(
        result(
            '1',
            '{"content":[{"type":"text","text":"3"}],"structuredContent":{"sum":3,"of":[1,2]}}',
        ),
    );
    expect(adding('2025-06-18').answer(server, 1, { tool: structured })).toContain(
        '"structuredContent":{"sum":3,"of":[1,2]}}',
    );
    // The oldest revision has no place for the structure, which is still held to the schema.
    expect(adding('2025-03-26').answer(server, 1, { tool: structured })).toBe(
        result('1', '{"content":[{"type":"text","text":"3"}]}'),
    );
    expect(adding('2025-11-25').answer(server, 1, { tool: structured.failed() })).toBe(
        result(
            '1',
            '{"content":[{"type":"text","text":"3"}],"structuredContent":{"sum":3,"of":[1,2]},' +
                '"isError":true}',
        ),
    );
    expect(adding('2025-11-25').answer(server, 1, { tool: gave('no').failed() })).toBe(
        result('1', '{"content":[{"type":"text","text":"no"}],"isError":true}'),
    );
    // A server that offers the tool no more promises nothing of it.
    const bare = new Server({ name: 'acme', version: '1' });
    expect(adding('2025-11-25').answer(bare, 1, { tool: gave('3') })).toBe(
        result('1', '{"content":[{"type":"text","text":"3"}]}'),
    );
});

test('each block is written where its revision has a form for it', () => {
    const server = acme();
    const blocks = [
        Content.text('t'),
        Content.image(utf8('foo'), 'image/png'),
        Content.audio(utf8('foo'), 'audio/wav'),
        Content.embedded(Contents.blob('file:///a', undefined, utf8('foo'))),
    ];
    const written =
        '{"type":"text","text":"t"},{"type":"image","data":"Zm9v","mimeType":"image/png"},' +
        '{"type":"audio","data":"Zm9v","mimeType":"audio/wav"},' +
        '{"type":"resource","resource":{"uri":"file:///a","blob":"Zm9v"}}';
    const link = Content.link('file:///a', 'a');
    const call = request('5', 'tools/call', '{"name":"echo"}');
    for (const revision of REVISIONS) {
        const session = ready(revision);
        session.receive(server, call);
        expect(session.answer(server, 1, { tool: new ToolResult(blocks) })).toBe(
            result('5', `{"content":[${written}]}`),
        );
    }
    const old = ready('2025-03-26');
    old.receive(server, call);
    const linked = { tool: new ToolResult([...blocks, link]) };
    expect(refusal(() => old.answer(server, 1, linked))).toEqual(['unsupported', undefined]);
    expect(old.pending()).toBe(1);
    const june = ready('2025-06-18');
    june.receive(server, call);
    expect(june.answer(server, 1, linked)).toBe(
        result(
            '5',
            `{"content":[${written},{"type":"resource_link","uri":"file:///a","name":"a"}]}`,
        ),
    );
});

test('an answer that does not fit leaves the question open', () => {
    const server = acme();
    const session = adding('2025-11-25');
    const none = new ToolResult([]);
    const a: Outcome = { tool: gave('a') };
    expect(refusal(() => session.answer(server, 2, a))).toEqual(['unasked', undefined]);
    expect(refusal(() => session.answer(server, 0, a))).toEqual(['unasked', undefined]);
    for (const other of [{ resource: [] }, { prompt: new Prompted() }, 'not_found'] as const) {
        expect(refusal(() => session.answer(server, 1, other))).toEqual(['mismatched', undefined]);
    }
    for (const structured of ['{', '[]', '1', '{"sum":1,"sum":2}', '']) {
        expect(
            refusal(() => session.answer(server, 1, { tool: none.structured(structured) })),
            structured,
        ).toEqual(['bad_structured', undefined]);
    }
    expect(refusal(() => session.answer(server, 1, { tool: gave('3') }))).toEqual([
        'off_schema',
        undefined,
    ]);
    expect(refusal(() => session.answer(server, 1, { tool: none.structured('{}') }))).toEqual([
        'off_schema',
        'required',
    ]);
    expect(session.pending()).toBe(1);
    expect(said(session, server, request('9', 'ping'))).toBe(result('9', '{}'));
    // A failure of the tool's own is held to no schema.
    expect(session.answer(server, 1, { tool: gave('no').failed() })).toBe(
        result('1', '{"content":[{"type":"text","text":"no"}],"isError":true}'),
    );
    expect(session.pending()).toBe(0);
    session.receive(server, request('2', 'tools/call', '{"name":"echo"}'));
    expect(session.answer(server, 2, 'failed')).toBe(failure('2', -32_603, 'Internal error'));
    expect(session.pending()).toBe(0);
});

test('what a tool gave is read within the server’s limits and held to what it promised', () => {
    const limits = new Limits().depth(2);
    const server = new Server({ name: 'acme', version: '1' }, limits)
        .tool({ name: 'free', input: OBJECT })
        .tool({ name: 'held', input: OBJECT, output: OBJECT });
    const session = ready();
    session.receive(server, request('1', 'tools/call', '{"name":"free"}'));
    session.receive(server, request('2', 'tools/call', '{"name":"held"}'));
    const deep = { tool: new ToolResult([]).structured('{"a":{"b":{}}}') };
    expect(refusal(() => session.answer(server, 1, deep))).toEqual(['bad_structured', undefined]);
    // A tool that promised nothing may give any object, or none.
    expect(session.answer(server, 1, { tool: new ToolResult([]).structured('{"a":{}}') })).toBe(
        result('1', '{"content":[],"structuredContent":{"a":{}}}'),
    );
    // What the schema reader cannot read, a value past its mebibyte, meets no schema.
    const long = new ToolResult([]).structured(`{"pad":"${'x'.repeat(1024 * 1024)}"}`);
    expect(refusal(() => session.answer(server, 2, { tool: long }))).toEqual([
        'off_schema',
        'too_large',
    ]);
    expect(session.answer(server, 2, { tool: long.failed() })).toContain('"isError":true}');
});

test('a resource is read by its URI, and one that is not there is said so', () => {
    const server = acme();
    const session = ready();
    const read = (id: string, params?: string): string => request(id, 'resources/read', params);
    expect(shown(session.receive(server, read('1', '{"uri":"file:///a"}')))).toEqual([
        { ticket: 1, progress: false, ask: { kind: 'resource', uri: 'file:///a' } },
    ]);
    expect(refusal(() => session.answer(server, 1, { tool: gave('a') }))).toEqual([
        'mismatched',
        undefined,
    ]);
    expect(refusal(() => session.answer(server, 1, { prompt: new Prompted() }))).toEqual([
        'mismatched',
        undefined,
    ]);
    const contents = [
        Contents.text('file:///a', 'text/plain', 'hi'),
        Contents.blob('file:///a', undefined, utf8('foo')),
    ];
    expect(session.answer(server, 1, { resource: contents })).toBe(
        result(
            '1',
            '{"contents":[{"uri":"file:///a","mimeType":"text/plain","text":"hi"},' +
                '{"uri":"file:///a","blob":"Zm9v"}]}',
        ),
    );
    // A URI is read up to its bound, sixteen bytes here, and no further.
    const meta = '"_meta":{"progressToken":"p"}';
    expect(shown(session.receive(server, read('2', `{"uri":"file:///abcdefgh",${meta}}`)))).toEqual(
        [{ ticket: 2, progress: true, ask: { kind: 'resource', uri: 'file:///abcdefgh' } }],
    );
    expect(session.answer(server, 2, 'not_found')).toBe(
        failure('2', -32_002, 'Resource not found', ',"data":{"uri":"file:///abcdefgh"}'),
    );
    for (const params of [
        '{"uri":"file:///abcdefghi"}',
        '{"uri":"file:///abcdefgé"}',
        '{"uri":""}',
        '{"uri":1}',
        '{}',
        '{"uri":"a","_meta":[]}',
        '["a"]',
        undefined,
    ]) {
        expect(said(session, server, read('3', params)), params).toBe(invalidParams('3'));
    }
    expect(session.pending()).toBe(0);
    session.receive(server, read('4', '{"uri":"a:b"}'));
    expect(session.answer(server, 3, 'failed')).toBe(failure('4', -32_603, 'Internal error'));
});

test('a prompt is given its arguments in the prompt’s own order', () => {
    const server = acme();
    const session = ready();
    const get = (id: string, params?: string): string => request(id, 'prompts/get', params);
    const both = '{"name":"review","arguments":{"style":"terse","code":"fn"}}';
    expect(shown(session.receive(server, get('1', both)))).toEqual([
        {
            ticket: 1,
            progress: false,
            ask: {
                kind: 'prompt',
                name: 'review',
                arguments: [
                    ['code', 'fn'],
                    ['style', 'terse'],
                ],
            },
        },
    ]);
    for (const other of [{ tool: gave('a') }, { resource: [] }, 'not_found'] as const) {
        expect(refusal(() => session.answer(server, 1, other))).toEqual(['mismatched', undefined]);
    }
    const prompted = new Prompted()
        .description('d')
        .user(Content.text('u'))
        .assistant(Content.text('a'));
    expect(session.answer(server, 1, { prompt: prompted })).toBe(
        result(
            '1',
            '{"description":"d","messages":[{"role":"user","content":{"type":"text","text":"u"}},' +
                '{"role":"assistant","content":{"type":"text","text":"a"}}]}',
        ),
    );
    const one = '{"name":"review","arguments":{"code":"fn"},"_meta":{"progressToken":"p"}}';
    expect(shown(session.receive(server, get('2', one)))).toEqual([
        {
            ticket: 2,
            progress: true,
            ask: { kind: 'prompt', name: 'review', arguments: [['code', 'fn']] },
        },
    ]);
    expect(session.answer(server, 2, { prompt: new Prompted() })).toBe(
        result('2', '{"messages":[]}'),
    );
    // A prompt that takes none is given none, with no arguments named or an empty object.
    const plain = new Server({ name: 'acme', version: '1' }).prompt({ name: 'plain' });
    for (const params of ['{"name":"plain"}', '{"name":"plain","arguments":{}}']) {
        expect(shown(ready().receive(plain, get('1', params)))).toEqual([
            { ticket: 1, progress: false, ask: { kind: 'prompt', name: 'plain', arguments: [] } },
        ]);
    }
});

test('arguments a prompt does not take are refused', () => {
    const server = acme();
    const session = ready();
    for (const params of [
        '{"name":"nope"}',
        '{"name":1}',
        '{}',
        '{"name":"review"}',
        '{"name":"review","arguments":{"style":"terse"}}',
        '{"name":"review","arguments":{"code":"fn","other":"x"}}',
        '{"name":"review","arguments":{"code":1}}',
        '{"name":"review","arguments":{"code":"fn","style":null}}',
        '{"name":"review","arguments":[]}',
        '{"name":"review","arguments":{"code":"fn"},"_meta":{"progressToken":[]}}',
        '["review"]',
        undefined,
    ]) {
        expect(said(session, server, request('4', 'prompts/get', params)), params).toBe(
            invalidParams('4'),
        );
    }
    expect(session.pending()).toBe(0);
});

test('a prompt is found by its name among the others', () => {
    const get = (name: string): string => request('1', 'prompts/get', `{"name":"${name}"}`);
    const both = acme().prompt({ name: 'plain' });
    expect(shown(ready().receive(both, get('plain')))).toEqual([
        { ticket: 1, progress: false, ask: { kind: 'prompt', name: 'plain', arguments: [] } },
    ]);
    // A name no prompt has is refused, also where the prompt there is would take what is given.
    const plain = new Server({ name: 'acme', version: '1' }).prompt({ name: 'plain' });
    expect(said(ready(), plain, get('nope'))).toBe(invalidParams('1'));
});

test('a prompt’s link has no form in 2025-03-26', () => {
    const server = acme();
    const session = ready('2025-03-26');
    session.receive(
        server,
        request('1', 'prompts/get', '{"name":"review","arguments":{"code":"fn"}}'),
    );
    const linked = new Prompted().user(Content.link('file:///a', 'a'));
    expect(refusal(() => session.answer(server, 1, { prompt: linked }))).toEqual([
        'unsupported',
        undefined,
    ]);
    expect(session.answer(server, 1, { prompt: new Prompted().user(Content.text('u')) })).toBe(
        result('1', '{"messages":[{"role":"user","content":{"type":"text","text":"u"}}]}'),
    );
    const june = ready('2025-06-18');
    june.receive(
        server,
        request('1', 'prompts/get', '{"name":"review","arguments":{"code":"fn"}}'),
    );
    expect(june.answer(server, 1, { prompt: linked })).toBe(
        result(
            '1',
            '{"messages":[{"role":"user","content":' +
                '{"type":"resource_link","uri":"file:///a","name":"a"}}]}',
        ),
    );
});
