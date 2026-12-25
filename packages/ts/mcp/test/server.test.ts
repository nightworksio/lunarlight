import { expect, test } from 'vitest';

import { Limits, type Reason, Server } from '../src/index.ts';
import { OBJECT, refusal } from './acme.ts';

/** A server named `acme`, within `limits`. */
function acme(limits: Limits = new Limits()): Server {
    return new Server({ name: 'acme', version: '1.0.0' }, limits);
}

test('a server keeps what it was given, in the order it came', () => {
    const info = { name: 'acme', version: '1.0.0', title: 'Acme' };
    const limits = new Limits().page(2);
    const server = new Server(info, limits);
    expect(server.info()).toEqual(info);
    expect(server.limits()).toBe(limits);
    expect(new Server(info).limits().mostPage()).toBe(100);
    expect([server.told(), server.changes()]).toEqual([undefined, false]);
    expect([server.tools(), server.resources(), server.templates(), server.prompts()]).toEqual([
        [],
        [],
        [],
        [],
    ]);
    const built = server
        .instructions('Ask.')
        .changing()
        .tool({ name: 'a', input: OBJECT })
        .tool({ name: 'b', input: OBJECT, output: OBJECT, title: 'B', description: 'Does b.' })
        .resource({ uri: 'file:///a', name: 'a' })
        .resource({ uri: 'file:///b', name: 'a', title: 'B', description: 'd', mime: 'text/plain' })
        .template({ uri: 'file:///{p}', name: 'files' })
        .template({ uri: 'file:///a', name: 'a' })
        .prompt({ name: 'p' })
        .prompt({
            name: 'q',
            title: 'Q',
            description: 'Asks.',
            arguments: [{ name: 'x', description: 'An x.', required: true }, { name: 'y' }],
        });
    expect([built.told(), built.changes()]).toEqual(['Ask.', true]);
    expect(built.info()).toEqual(info);
    expect(built.limits()).toBe(limits);
    expect(built.tools().map(({ name, title, description }) => [name, title, description])).toEqual(
        [
            ['a', undefined, undefined],
            ['b', 'B', 'Does b.'],
        ],
    );
    expect(built.tools().map((tool) => [tool.input.text, tool.output?.text])).toEqual([
        [OBJECT, undefined],
        [OBJECT, OBJECT],
    ]);
    expect(built.resources()).toEqual([
        { uri: 'file:///a', name: 'a', title: undefined, description: undefined, mime: undefined },
        { uri: 'file:///b', name: 'a', title: 'B', description: 'd', mime: 'text/plain' },
    ]);
    expect(built.templates().map(({ uri }) => uri)).toEqual(['file:///{p}', 'file:///a']);
    expect(built.prompts()).toEqual([
        { name: 'p', title: undefined, description: undefined, arguments: [] },
        {
            name: 'q',
            title: 'Q',
            description: 'Asks.',
            arguments: [
                { name: 'x', description: 'An x.', required: true },
                { name: 'y', description: undefined, required: undefined },
            ],
        },
    ]);
    // Each step answered a server of its own.
    expect([server.told(), server.changes(), server.tools()]).toEqual([undefined, false, []]);
});

test('a server holds a copy of what it was handed', () => {
    const info = { name: 'acme', version: '1.0.0' };
    const resource = { uri: 'file:///a', name: 'a' };
    const taken = [{ name: 'x' }];
    const server = new Server(info).resource(resource).prompt({ name: 'p', arguments: taken });
    info.name = 'other';
    resource.name = 'other';
    taken.push({ name: 'y' });
    expect(server.info().name).toBe('acme');
    expect(server.resources()[0]?.name).toBe('a');
    expect(server.prompts()[0]?.arguments).toHaveLength(1);
});

test('a schema is read as it is given and listed on one line', () => {
    const input = '{\n  "type": "object",\n  "required": [ "a b" ],\n  "minimum": 1.50\n}';
    const [tool] = acme().tool({ name: 'a', input, output: ' { "type" : "object" } ' }).tools();
    expect(tool?.input.text).toBe('{"type":"object","required":["a b"],"minimum":1.50}');
    expect(tool?.output?.text).toBe(OBJECT);
    expect(tool?.input.schema.check('{"a b":1}')).toBeUndefined();
    expect(tool?.input.schema.check('{}')?.keyword).toBe('required');
    expect(tool?.output?.schema.check('1')?.keyword).toBe('type');
});

test('a schema that is no JSON Schema object is refused by the schema reader’s word', () => {
    for (const [schema, detail] of [
        ['{', 'json'],
        ['true', 'invalid'],
        ['false', 'invalid'],
        ['[]', 'invalid'],
        ['1', 'invalid'],
        ['{"minimun": 0}', 'untaken'],
        ['{"type":"nothing"}', 'invalid'],
    ] as const) {
        expect(
            refusal(() => acme().tool({ name: 'a', input: schema })),
            schema,
        ).toEqual(['bad_schema', detail]);
        expect(
            refusal(() => acme().tool({ name: 'a', input: OBJECT, output: schema })),
            schema,
        ).toEqual(['bad_schema', detail]);
    }
    // A schema `schema` reads within its own limits is still held to the server's.
    const deep = '{"properties":{"a":{"properties":{"b":{}}}}}';
    expect(acme(new Limits().depth(5)).tool({ name: 'a', input: deep }).tools()).toHaveLength(1);
    expect(refusal(() => acme(new Limits().depth(4)).tool({ name: 'a', input: deep }))).toEqual([
        'bad_schema',
        'invalid',
    ]);
});

test('a name is not empty, within its bound, and holds no control character', () => {
    const limits = new Limits().name(4).uri(6);
    const bad: [Reason, undefined] = ['bad_name', undefined];
    for (const name of ['', 'abcde', 'ééé', 'a\nb', 'a\u007f', 'a\u0085', '\u0000']) {
        expect(
            refusal(() => acme(limits).tool({ name, input: OBJECT })),
            name,
        ).toEqual(bad);
        expect(
            refusal(() => acme(limits).prompt({ name })),
            name,
        ).toEqual(bad);
        expect(refusal(() => acme(limits).prompt({ name: 'p', arguments: [{ name }] }))).toEqual(
            bad,
        );
        expect(
            refusal(() => acme(limits).resource({ uri: 'a:b', name })),
            name,
        ).toEqual(bad);
        expect(
            refusal(() => acme(limits).template({ uri: 'a:b', name })),
            name,
        ).toEqual(bad);
    }
    for (const uri of ['', 'a:bcdef', 'a:ééé', 'a:\tb']) {
        expect(
            refusal(() => acme(limits).resource({ uri, name: 'a' })),
            uri,
        ).toEqual(bad);
        expect(
            refusal(() => acme(limits).template({ uri, name: 'a' })),
            uri,
        ).toEqual(bad);
    }
    const built = acme(limits)
        .tool({ name: 'abcd', input: OBJECT })
        .tool({ name: 'éé', input: OBJECT })
        .prompt({ name: 'abcd', arguments: [{ name: 'abcd' }] })
        .resource({ uri: 'a:bcde', name: 'abcd' })
        .template({ uri: 'a:éé', name: 'a b' });
    expect(built.tools()).toHaveLength(2);
    expect(built.resources()).toHaveLength(1);
    expect(built.templates()).toHaveLength(1);
    expect(built.prompts()).toHaveLength(1);
});

test('a name or a URI is given once among its kind', () => {
    const twice: [Reason, undefined] = ['duplicate', undefined];
    const server = acme()
        .tool({ name: 'a', input: OBJECT })
        .tool({ name: 'b', input: OBJECT })
        .resource({ uri: 'file:///a', name: 'a' })
        .resource({ uri: 'file:///b', name: 'a' })
        .template({ uri: 'file:///t', name: 'a' })
        .template({ uri: 'file:///u', name: 'a' })
        .prompt({ name: 'a' })
        .prompt({ name: 'b' });
    for (const name of ['a', 'b']) {
        expect(refusal(() => server.tool({ name, input: OBJECT }))).toEqual(twice);
        expect(refusal(() => server.prompt({ name }))).toEqual(twice);
        expect(refusal(() => server.resource({ uri: `file:///${name}`, name: 'c' }))).toEqual(
            twice,
        );
    }
    for (const uri of ['file:///t', 'file:///u']) {
        expect(refusal(() => server.template({ uri, name: 'c' }))).toEqual(twice);
    }
    // Each kind is counted apart: a resource's URI may be a template's, and a tool's name a
    // prompt's.
    const mixed = server
        .tool({ name: 'c', input: OBJECT })
        .resource({ uri: 'file:///t', name: 'a' })
        .template({ uri: 'file:///a', name: 'a' })
        .prompt({ name: 'c', arguments: [{ name: 'x' }, { name: 'y' }] });
    expect(mixed.resources()).toHaveLength(3);
    expect(mixed.templates()).toHaveLength(3);
    for (const taken of [
        [{ name: 'x' }, { name: 'x' }],
        [{ name: 'x' }, { name: 'y' }, { name: 'x' }],
        [{ name: 'x' }, { name: 'y' }, { name: 'y' }],
    ]) {
        expect(refusal(() => server.prompt({ name: 'c', arguments: taken }))).toEqual(twice);
    }
});

test('each kind is listed up to the limits and no further', () => {
    const many: [Reason, undefined] = ['too_many', undefined];
    const full = acme(new Limits().entries(1))
        .tool({ name: 'a', input: OBJECT })
        .resource({ uri: 'file:///a', name: 'a' })
        .template({ uri: 'file:///a', name: 'a' })
        .prompt({ name: 'a', arguments: [{ name: 'x' }] });
    expect(refusal(() => full.tool({ name: 'b', input: OBJECT }))).toEqual(many);
    expect(refusal(() => full.resource({ uri: 'file:///b', name: 'b' }))).toEqual(many);
    expect(refusal(() => full.template({ uri: 'file:///b', name: 'b' }))).toEqual(many);
    expect(refusal(() => full.prompt({ name: 'b' }))).toEqual(many);
    const none = acme(new Limits().entries(0));
    expect(refusal(() => none.tool({ name: 'a', input: OBJECT }))).toEqual(many);
    const two = acme(new Limits().entries(2));
    const taken = [{ name: 'x' }, { name: 'y' }];
    expect(two.prompt({ name: 'a', arguments: taken }).prompts()).toHaveLength(1);
    expect(refusal(() => two.prompt({ name: 'a', arguments: [...taken, { name: 'z' }] }))).toEqual(
        many,
    );
});

test('the first thing wrong is what a server is refused for', () => {
    const one = acme(new Limits().entries(1).name(2));
    const full = one.tool({ name: 'a', input: OBJECT }).prompt({ name: 'a' });
    // A name before the room, the room before a name given twice, and that before the schema.
    expect(refusal(() => full.tool({ name: 'abc', input: '{' }))).toEqual(['bad_name', undefined]);
    expect(refusal(() => full.tool({ name: 'a', input: '{' }))).toEqual(['too_many', undefined]);
    expect(
        refusal(() => acme().tool({ name: 'a', input: OBJECT }).tool({ name: 'a', input: '{' })),
    ).toEqual(['duplicate', undefined]);
    expect(refusal(() => acme().tool({ name: 'a', input: '{', output: 'true' }))).toEqual([
        'bad_schema',
        'json',
    ]);
    // A resource's URI before its name, and both before the room.
    const held = one.resource({ uri: 'a:b', name: 'a' });
    expect(refusal(() => held.resource({ uri: '', name: 'abc' }))).toEqual(['bad_name', undefined]);
    expect(refusal(() => held.resource({ uri: 'a:b', name: 'abc' }))).toEqual([
        'bad_name',
        undefined,
    ]);
    expect(refusal(() => held.resource({ uri: 'a:b', name: 'a' }))).toEqual([
        'too_many',
        undefined,
    ]);
    // A prompt's own name and room before its arguments, their count before their names, and a
    // name that cannot be listed before one given twice.
    const taken = [{ name: 'abc' }, { name: 'abc' }];
    expect(refusal(() => full.prompt({ name: 'abc', arguments: taken }))).toEqual([
        'bad_name',
        undefined,
    ]);
    expect(refusal(() => full.prompt({ name: 'b', arguments: taken }))).toEqual([
        'too_many',
        undefined,
    ]);
    expect(refusal(() => one.prompt({ name: 'b', arguments: taken }))).toEqual([
        'too_many',
        undefined,
    ]);
    const roomy = acme(new Limits().name(2));
    expect(refusal(() => roomy.prompt({ name: 'b', arguments: taken }))).toEqual([
        'bad_name',
        undefined,
    ]);
    expect(
        refusal(() =>
            roomy.prompt({ name: 'b', arguments: [{ name: 'x' }, { name: 'x' }, { name: 'abc' }] }),
        ),
    ).toEqual(['duplicate', undefined]);
});
