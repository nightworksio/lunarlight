import { expect, test } from 'vitest';

import { type Hints, Limits, Server } from '../src/index.ts';
import { OBJECT, acme, invalidParams, ready, request, result, said } from './acme.ts';

const ADD_IN =
    '"inputSchema":{"type":"object","properties":{"a":{"type":"integer"}},"required":["a"]}';
const ADD_OUT = '"outputSchema":{"type":"object","required":["sum"]}';
const ECHO = '{"name":"echo","inputSchema":{"type":"object"}}';
const THIRD = '{"name":"third","inputSchema":{"type":"object"}}';

test('tools are listed a page at a time, as their revision writes them', () => {
    const server = acme();
    const old = `{"name":"add","description":"Adds.",${ADD_IN}}`;
    const titled = `{"name":"add","title":"Add","description":"Adds.",${ADD_IN},${ADD_OUT}}`;
    for (const [revision, add] of [
        ['2025-03-26', old],
        ['2025-06-18', titled],
        ['2025-11-25', titled],
    ] as const) {
        const session = ready(revision);
        const first = `{"tools":[${add},${ECHO}],"nextCursor":"2"}`;
        expect(said(session, server, request('1', 'tools/list', '{}'))).toBe(result('1', first));
        expect(said(session, server, request('2', 'tools/list'))).toBe(result('2', first));
        expect(said(session, server, request('3', 'tools/list', '{"cursor":"2"}'))).toBe(
            result('3', `{"tools":[${THIRD}]}`),
        );
        expect(said(session, server, request('4', 'tools/list', '{"cursor":"1"}'))).toBe(
            result('4', `{"tools":[${ECHO},${THIRD}]}`),
        );
    }
});

test('a cursor is a place the server gave, within the list', () => {
    const server = acme();
    const session = ready();
    for (const cursor of ['"0"', '"3"', '"4"', '"-1"', '"01"', '"1.0"', '" 1"', '"a"', '""']) {
        const params = `{"cursor":${cursor}}`;
        expect(said(session, server, request('1', 'tools/list', params)), params).toBe(
            invalidParams('1'),
        );
    }
    for (const cursor of ['1', 'null', 'true', '["1"]', '{}']) {
        const params = `{"cursor":${cursor}}`;
        expect(said(session, server, request('1', 'tools/list', params)), params).toBe(
            invalidParams('1'),
        );
    }
    expect(said(session, server, request('1', 'tools/list', '["1"]'))).toBe(invalidParams('1'));
});

test('a page holds as many as the limits say, and the last names no cursor', () => {
    const paged = (page: number, cursor?: string): unknown => {
        const params = cursor === undefined ? '{}' : `{"cursor":"${cursor}"}`;
        const server = acme(new Limits().page(page));
        return said(ready('2025-03-26'), server, request('1', 'tools/list', params));
    };
    const add = `{"name":"add","description":"Adds.",${ADD_IN}}`;
    expect(paged(1)).toBe(result('1', `{"tools":[${add}],"nextCursor":"1"}`));
    expect(paged(1, '1')).toBe(result('1', `{"tools":[${ECHO}],"nextCursor":"2"}`));
    expect(paged(1, '2')).toBe(result('1', `{"tools":[${THIRD}]}`));
    expect(paged(3)).toBe(result('1', `{"tools":[${add},${ECHO},${THIRD}]}`));
    expect(paged(4)).toBe(result('1', `{"tools":[${add},${ECHO},${THIRD}]}`));
    expect(paged(100, '2')).toBe(result('1', `{"tools":[${THIRD}]}`));
});

test('resources and templates are listed with what they say of themselves', () => {
    const server = acme();
    const rest = '"description":"First.","mimeType":"text/plain"';
    for (const [revision, title] of [
        ['2025-03-26', ''],
        ['2025-06-18', '"title":"A",'],
        ['2025-11-25', '"title":"A",'],
    ] as const) {
        const session = ready(revision);
        expect(said(session, server, request('1', 'resources/list', '{}'))).toBe(
            result('1', `{"resources":[{"uri":"file:///a","name":"a",${title}${rest}}]}`),
        );
        expect(said(session, server, request('2', 'resources/templates/list'))).toBe(
            result('2', '{"resourceTemplates":[{"uriTemplate":"file:///{p}","name":"files"}]}'),
        );
        for (const method of ['resources/list', 'resources/templates/list']) {
            expect(said(session, server, request('3', method, '{"cursor":"1"}'))).toBe(
                invalidParams('3'),
            );
            expect(said(session, server, request('3', method, '[]'))).toBe(invalidParams('3'));
        }
    }
    const paged = new Server({ name: 'acme', version: '1' }, new Limits().page(1))
        .resource({ uri: 'a:1', name: 'one' })
        .resource({ uri: 'a:2', name: 'two' })
        .template({ uri: 'a:{x}', name: 'x', title: 'X', description: 'An x.', mime: 'text/x' })
        .template({ uri: 'a:{y}', name: 'y' });
    const session = ready();
    expect(said(session, paged, request('1', 'resources/list'))).toBe(
        result('1', '{"resources":[{"uri":"a:1","name":"one"}],"nextCursor":"1"}'),
    );
    expect(said(session, paged, request('1', 'resources/list', '{"cursor":"1"}'))).toBe(
        result('1', '{"resources":[{"uri":"a:2","name":"two"}]}'),
    );
    expect(said(session, paged, request('1', 'resources/templates/list'))).toBe(
        result(
            '1',
            '{"resourceTemplates":[{"uriTemplate":"a:{x}","name":"x","title":"X",' +
                '"description":"An x.","mimeType":"text/x"}],"nextCursor":"1"}',
        ),
    );
    expect(said(session, paged, request('1', 'resources/templates/list', '{"cursor":"1"}'))).toBe(
        result('1', '{"resourceTemplates":[{"uriTemplate":"a:{y}","name":"y"}]}'),
    );
});

test('prompts are listed with the arguments they take', () => {
    const server = acme();
    const takes =
        '"arguments":[{"name":"code","description":"Code.","required":true},{"name":"style"}]';
    for (const [revision, title] of [
        ['2025-03-26', ''],
        ['2025-06-18', '"title":"Review",'],
        ['2025-11-25', '"title":"Review",'],
    ] as const) {
        const session = ready(revision);
        expect(said(session, server, request('1', 'prompts/list', '{}'))).toBe(
            result(
                '1',
                `{"prompts":[{"name":"review",${title}"description":"Reviews.",${takes}}]}`,
            ),
        );
        expect(said(session, server, request('1', 'prompts/list', '{"cursor":"1"}'))).toBe(
            invalidParams('1'),
        );
        expect(said(session, server, request('1', 'prompts/list', '[]'))).toBe(invalidParams('1'));
    }
    const paged = new Server({ name: 'acme', version: '1' }, new Limits().page(1))
        .prompt({ name: 'plain' })
        .prompt({ name: 'loose', arguments: [{ name: 'x', required: false }] });
    expect(said(ready(), paged, request('1', 'prompts/list'))).toBe(
        result('1', '{"prompts":[{"name":"plain"}],"nextCursor":"1"}'),
    );
    expect(said(ready(), paged, request('1', 'prompts/list', '{"cursor":"1"}'))).toBe(
        result('1', '{"prompts":[{"name":"loose","arguments":[{"name":"x"}]}]}'),
    );
});

test('a schema is listed on one line, as it was written', () => {
    const input = '{\n  "type": "object",\n  "required": [ "a b" ],\n  "minimum": 1.50\n}';
    const server = new Server({ name: 'acme', version: '1' }).tool({
        name: 'a',
        input,
        output: ` ${OBJECT} `,
    });
    expect(said(ready(), server, request('1', 'tools/list'))).toBe(
        result(
            '1',
            '{"tools":[{"name":"a","inputSchema":{"type":"object","required":["a b"],' +
                '"minimum":1.50},"outputSchema":{"type":"object"}}]}',
        ),
    );
});

test('a tool is listed with the hints it was given and no other', () => {
    const listed = (hints?: Hints): unknown => {
        const tool = { name: 't', input: OBJECT, hints };
        const server = new Server({ name: 'acme', version: '1' }).tool(tool);
        return said(ready('2025-03-26'), server, request('1', 'tools/list'));
    };
    const written = (annotations: string): string =>
        result('1', `{"tools":[{"name":"t","inputSchema":${OBJECT}${annotations}}]}`);
    expect(listed()).toBe(written(''));
    expect(listed({})).toBe(written(''));
    expect(listed({ readOnly: true })).toBe(written(',"annotations":{"readOnlyHint":true}'));
    expect(listed({ readOnly: false, destructive: true, idempotent: false, openWorld: true })).toBe(
        written(
            ',"annotations":{"readOnlyHint":false,"destructiveHint":true,' +
                '"idempotentHint":false,"openWorldHint":true}',
        ),
    );
});
