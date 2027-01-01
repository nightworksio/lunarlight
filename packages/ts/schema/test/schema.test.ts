import { inspect } from 'node:util';

import { parse } from '@nightworksio/lunarlight-json';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    BOUNDS,
    BYTES,
    compare,
    DEPTH,
    DIALECT,
    DOCUMENTS,
    isStrings,
    KEYWORDS,
    KINDS,
    Limits,
    MOST_DEPTH,
    NESTING,
    PATTERN,
    SCHEMAS,
    Schema,
    SchemaError,
    WORK,
    says,
} from '../src/index.ts';
import { Index, resolved, uriOf } from '../src/found.ts';
import { holds, taken } from '../src/keyword.ts';
import { same } from '../src/model.ts';
import { refusal } from './refusal.ts';

test("the constants are the crate's", () => {
    const table = tables('schema');
    expect(table['DIALECT']).toBe(DIALECT);
    expect(table['KEYWORDS']).toEqual(KEYWORDS);
    expect(table['KINDS']).toEqual(KINDS);
    expect(says('untaken')).toBe('the keyword is not one this reader takes');
    expect(says('too_much', 5)).toBe('the check does more work than its limit of 5');
    expect(table['BOUNDS']).toEqual(BOUNDS);
    expect(table['LIMITS']).toEqual({
        bytes: BYTES,
        depth: DEPTH,
        documents: DOCUMENTS,
        most_depth: MOST_DEPTH,
        nesting: NESTING,
        pattern: PATTERN,
        schemas: SCHEMAS,
        work: WORK,
    });
    expect(new Limits().toJSON()).toEqual({
        bytes: BYTES,
        depth: DEPTH,
        documents: DOCUMENTS,
        schemas: SCHEMAS,
        pattern: PATTERN,
        nesting: NESTING,
        work: WORK,
    });
});

test('every keyword is taken once, and says where it holds schemas', () => {
    expect(new Set(KEYWORDS).size).toBe(KEYWORDS.length);
    for (const refused of ['$dynamicRef', 'unevaluatedItems', 'definitions', 'minimun', '']) {
        expect(taken(refused), refused).toBe(false);
    }
    const holding = (kind: string): string[] => KEYWORDS.filter((one) => holds(one) === kind);
    expect(holding('one')).toEqual([
        'items',
        'contains',
        'additionalProperties',
        'propertyNames',
        'not',
        'if',
        'then',
        'else',
        'contentSchema',
    ]);
    expect(holding('list')).toEqual(['prefixItems', 'allOf', 'anyOf', 'oneOf']);
    expect(holding('named')).toEqual([
        'properties',
        'patternProperties',
        'dependentSchemas',
        '$defs',
    ]);
    expect(holds('unknown')).toBe('nothing');
});

test('each bound is set alone and read back, and the depth held below a stack', () => {
    const limits = new Limits()
        .bytes(1)
        .depth(2)
        .documents(3)
        .schemas(4)
        .pattern(5)
        .nesting(6)
        .work(7);
    expect([
        limits.mostBytes(),
        limits.mostDepth(),
        limits.mostDocuments(),
        limits.mostSchemas(),
        limits.mostPattern(),
        limits.mostNesting(),
        limits.mostWork(),
    ]).toEqual([1, 2, 3, 4, 5, 6, 7]);
    expect([limits.json().mostBytes(), limits.json().mostDepth()]).toEqual([1, 2]);
    const held = new Limits().depth(100_000).nesting(100_000);
    expect([held.mostDepth(), held.mostNesting()]).toEqual([MOST_DEPTH, MOST_DEPTH]);
    const at = new Limits().depth(512).nesting(511);
    expect([at.mostDepth(), at.mostNesting()]).toEqual([512, 511]);
    expect(() => new Limits().work(-1)).toThrow(RangeError);
    expect(() => new Limits().bytes(1.5)).toThrow(RangeError);
});

test('a value is held to a schema, and the first place it is off named by its bytes', () => {
    const schema = Schema.read(
        '{"type": "object", "properties": {"age": {"type": "integer", "minimum": 0}}, "required": ["age"]}',
    );
    expect(schema.check('{"age": 42}')).toBeUndefined();
    const failure = schema.check('{"age": -1}');
    expect([failure?.keyword, failure?.at, failure?.span, failure?.document]).toEqual([
        'minimum',
        '/properties/age/minimum',
        [8, 10],
        '',
    ]);
    expect(String(failure)).toBe(
        'the value at bytes 8..10 does not meet `minimum` at "/properties/age/minimum" in ""',
    );
    expect(schema.limits().toJSON()).toEqual(new Limits().toJSON());
    expect(JSON.stringify(schema)).toBe('{"documents":1,"schemas":2}');
    expect(inspect(schema)).toBe('Schema { documents: 1, schemas: 2 }');
});

test('nothing of a value or a schema is shown', () => {
    const schema = Schema.read('{"properties": {"token": {"const": "s3cr3t", "maxLength": 1}}}');
    expect(inspect(schema)).not.toContain('s3cr3t');
    const failure = schema.check('{"token": "an0th3r"}');
    expect(failure?.keyword).toBe('const');
    expect(String(failure)).not.toContain('an0th3r');
    expect(inspect(failure)).not.toContain('an0th3r');
    const refused = refusal(() => schema.check('{"token": an0th3r}'));
    expect(refused.message).not.toContain('an0th3r');
});

test('a refusal names its place and keyword', () => {
    const untaken = refusal(() =>
        Schema.readAll('a.json', [['a.json', '{"properties": {"x": {"minimun": 0}}}']]),
    );
    expect(untaken.name).toBe('SchemaError');
    expect([untaken.kind, untaken.document, untaken.at, untaken.keyword, untaken.offset]).toEqual([
        'untaken',
        'a.json',
        '/properties/x/minimun',
        'minimun',
        undefined,
    ]);
    expect(untaken.message).toBe(
        'the keyword is not one this reader takes: `minimun`, in "a.json" at "/properties/x/minimun"',
    );
    const schema = refusal(() => Schema.readAll('a.json', [['a.json', '{\n"a" 1}']]));
    expect([schema.kind, schema.line, schema.offset, schema.isBound()]).toEqual([
        'unexpected',
        2,
        6,
        false,
    ]);
    expect(schema.message).toBe(
        'a character stands where JSON allows none, in "a.json" on line 2 at byte 6',
    );
    const value = refusal(() => Schema.read('{}').check('['));
    expect([value.kind, value.document, value.line, value.offset]).toEqual([
        'end',
        undefined,
        1,
        1,
    ]);
    expect(value.message).toBe(
        'the text ends before the value does, in the value checked on line 1 at byte 1',
    );
    // A bound of the json package is this package's own.
    const long = refusal(() => Schema.readAll('a', [['a', '{}']], new Limits().bytes(1)));
    expect([long.kind, long.what, long.limit, long.offset, long.isBound()]).toEqual([
        'too_large',
        'bytes',
        1,
        1,
        true,
    ]);
    const shallow = Schema.readAll('', [['', '{}']], new Limits().depth(1));
    const nests = refusal(() => shallow.check('[[]]'));
    expect([nests.kind, nests.what, nests.limit, nests.offset]).toEqual([
        'too_deep',
        'depth',
        1,
        1,
    ]);
    expect(nests.message).toBe(
        'the schema or the text nests past its limit of 1, in the value checked on line 1 at byte 1',
    );
    const tight = new Limits().nesting(1);
    const nested = Schema.readAll('', [['', '{"items": {"items": {}}}']], tight);
    const deep = refusal(() => nested.check('[[1]]'));
    expect([deep.kind, deep.document, deep.at, deep.keyword, deep.what, deep.limit]).toEqual([
        'too_deep',
        undefined,
        '',
        undefined,
        'nesting',
        1,
    ]);
    expect(deep.message).toBe(
        'the schema or the text nests past its limit of 1, in the value checked',
    );
    const remote = refusal(() => Schema.readAll('b.json', [['a.json', '{}']]));
    expect([remote.kind, remote.document, remote.at]).toEqual(['remote', 'b.json', '']);
    expect(remote.message).toBe(
        'the reference names a document that was not handed over, in "b.json" at ""',
    );
    expect(new Set(KINDS).size).toBe(KINDS.length);
    const said = KINDS.map((kind) => says(kind));
    expect(new Set(said).size).toBe(KINDS.length);
});

test('what an error says names its kind, and keeps its place private', () => {
    const said = (error: SchemaError): unknown => JSON.parse(JSON.stringify(error.said));
    const what = (kind: string, given: object = {}): unknown => ({
        id: `schema.kind.${kind}`,
        arguments: given,
    });
    expect(said(refusal(() => Schema.readAll('b.json', [['a.json', '{}']])))).toEqual({
        id: 'schema.place.schema',
        arguments: { what: what('remote'), document: null, at: null },
    });
    const untaken = refusal(() => Schema.readAll('a.json', [['a.json', '{"minimun": 0}']]));
    expect(untaken.message).toBe(
        'the keyword is not one this reader takes: `minimun`, in "a.json" at "/minimun"',
    );
    expect(said(untaken)).toEqual({
        id: 'schema.place.keyword',
        arguments: { what: what('untaken'), keyword: null, document: null, at: null },
    });
    const end = { id: 'json.kind.end', arguments: {} };
    const unread = refusal(() => Schema.readAll('a.json', [['a.json', '{']]));
    expect(said(unread)).toEqual({
        id: 'schema.place.schema_byte',
        arguments: { what: end, document: null, line: 1, byte: 1 },
    });
    const value = refusal(() => Schema.read('{}').check('['));
    expect(said(value)).toEqual({
        id: 'schema.place.value_byte',
        arguments: { what: end, line: 1, byte: 1 },
    });
    const nested = Schema.readAll('', [['', '{"items": {"items": {}}}']], new Limits().nesting(1));
    expect(said(refusal(() => nested.check('[[1]]')))).toEqual({
        id: 'schema.place.value',
        arguments: { what: what('too_deep', { limit: 1 }) },
    });
});

test('a keyword of the wrong shape is refused as invalid, at the keyword', () => {
    for (const [text, at] of [
        ['{"minimum": "x"}', '/minimum'],
        ['{"minLength": -1}', '/minLength'],
        ['{"required": 5}', '/required'],
        ['{"required": [5]}', '/required'],
        ['{"enum": 5}', '/enum'],
        ['{"pattern": 5}', '/pattern'],
        ['{"dependentRequired": 5}', '/dependentRequired'],
        ['{"type": 5}', '/type'],
        ['{"type": ["string", 5]}', '/type'],
        ['{"type": []}', '/type'],
        ['{"$id": 5}', '/$id'],
        ['{"$schema": 5}', '/$schema'],
        ['{"$ref": 5}', '/$ref'],
        ['{"properties": 5}', '/properties'],
        ['{"uniqueItems": 5}', '/uniqueItems'],
        ['{"multipleOf": 0}', '/multipleOf'],
    ] as const) {
        const refused = refusal(() => Schema.read(text));
        expect([refused.kind, refused.at], text).toEqual(['invalid', at]);
    }
});

test('an index this package handed out names an item, and any other is its fault', () => {
    expect(() => Schema.read('{}').place(1)).toThrow(RangeError);
    expect(resolved('https://a.example/b/c', '../d#e')).toBe('https://a.example/d#e');
    expect(() => resolved('no/scheme', 'a')).toThrow(RangeError);
    const document = parse('{"minimum": 1}');
    const index = new Index([{ name: '', uri: uriOf(''), document }], new Limits(), undefined);
    const root = document.root();
    expect(index.placedAt(0, root)).toBe(0);
    expect(() => index.placedAt(0, root.children[0] ?? root)).toThrow(RangeError);
});

test('a change between two models is named at its place, with whom it breaks', () => {
    const changes = (before: string, after: string): unknown[] =>
        compare(Schema.read(before).model(), Schema.read(after).model()).map((change) => [
            change.at,
            change.what,
            change.breaksReader,
            change.breaksWriter,
        ]);
    const string = '{"type": "string"}';
    expect(
        changes(
            `{"$defs": {"A": ${string}}, "$ref": "#/$defs/A"}`,
            `{"$defs": {"A": ${string}, "B": {"type": "integer"}}, "$ref": "#/$defs/A"}`,
        ),
    ).toEqual([['B', 'added', false, false]]);
    expect(changes('{"enum": [true, "a"]}', '{"enum": ["a"]}')).toEqual([
        ['# = true', 'value_removed', true, true],
    ]);
    expect(changes('{"enum": [1, 2]}', '{"enum": [1]}')).toEqual([
        ['# = 2', 'value_removed', true, true],
    ]);
    expect(changes('{"enum": [1.0, 2]}', '{"enum": [1, 2]}')).toEqual([]);
    const fields = '"type": "object", "properties": {"a": {"type": "string"}}';
    expect(
        changes(`{${fields}, "additionalProperties": {"type": "string"}}`, `{${fields}}`),
    ).toEqual([['#', 'widened', true, false]]);
    expect(changes('{"type": ["string", "null"]}', '{"type": ["integer", "null"]}')).toEqual([
        ['#', 'retyped', true, true],
    ]);
});

test('a model names its types in the order of their code points, and finds each', () => {
    const model = Schema.read(
        '{"$defs": {"🐲": {"type": "string"}, "Ａ": {"type": "number"}, "a": {"enum": ["red", "blue"]}}, "$ref": "#/$defs/a"}',
    ).model();
    expect(model.definitions().map((definition) => definition.name)).toEqual(['a', 'Ａ', '🐲']);
    expect(model.definition('a')?.shape).toEqual({
        kind: 'alias',
        type: {
            kind: 'enum',
            values: [
                { kind: 'string', text: 'red' },
                { kind: 'string', text: 'blue' },
            ],
        },
    });
    expect(model.definition('b')).toBeUndefined();
    expect(model.entry()).toEqual({ kind: 'named', name: 'a' });
    const narrower = Schema.read(
        '{"$defs": {"🐲": {"type": "string"}, "Ａ": {"type": "number"}, "a": {"enum": ["red"]}}, "$ref": "#/$defs/a"}',
    ).model();
    expect(compare(model, narrower)).toEqual([
        { at: 'a = "blue"', what: 'value_removed', breaksReader: true, breaksWriter: true },
    ]);
    expect(isStrings({ kind: 'enum', values: [] })).toBe(false);
    expect(isStrings({ kind: 'enum', values: [{ kind: 'null' }] })).toBe(false);
    expect(isStrings({ kind: 'string', format: undefined })).toBe(false);
    expect(same([1], [1, 2])).toBe(false);
    expect(same([1], { 0: 1 })).toBe(false);
    expect(same({ a: [1] }, { a: [1] })).toBe(true);
    expect(same(null, {})).toBe(false);
});

test('a value off a keyword is named by that keyword', () => {
    for (const [schema, value, keyword] of [
        ['{"type": "string"}', '1', 'type'],
        ['{"enum": ["a", 1]}', '"b"', 'enum'],
        ['{"enum": [[1]]}', '"x"', 'enum'],
        ['{"const": [1]}', '"x"', 'const'],
        ['{"const": [1]}', '[1, 2]', 'const'],
        ['{"const": [1, 2]}', '[1]', 'const'],
        ['{"maxItems": 1}', '[1, 2]', 'maxItems'],
        ['{"minItems": 2}', '[1]', 'minItems'],
        ['{"maxProperties": 1}', '{"a": 1, "b": 2}', 'maxProperties'],
        ['{"minProperties": 2}', '{"a": 1}', 'minProperties'],
        ['{"exclusiveMinimum": 1}', '1', 'exclusiveMinimum'],
        ['{"uniqueItems": true}', '[1, 2, 1]', 'uniqueItems'],
        ['{"multipleOf": 6}', '20', 'multipleOf'],
    ] as const) {
        expect(Schema.read(schema).check(value)?.keyword, schema).toBe(keyword);
    }
    expect(Schema.read('{"uniqueItems": true}').check('[1, 2, 3]')).toBeUndefined();
    expect(Schema.read('{"multipleOf": 0.5}').check('1')).toBeUndefined();
});

test('a length counts the characters of a string, each pair of surrogates one', () => {
    const length = (text: string): string[] =>
        [1, 2].flatMap((most) => {
            const failure = Schema.read(`{"maxLength": ${most}, "minLength": ${most}}`).check(
                JSON.stringify(text),
            );
            return failure === undefined ? [] : [`${failure.keyword} ${most}`];
        });
    expect(length('\u{10000}')).toEqual(['minLength 2']);
    expect(length('\u{10ffff}')).toEqual(['minLength 2']);
    expect(length('퟿')).toEqual(['maxLength 1']);
});

test('a value is checked within the work and the nesting the limits take, and to them', () => {
    const work = (most: number): unknown =>
        Schema.readAll('', [['', '{"enum": ["a"]}']], new Limits().work(most)).check('"a"');
    expect(work(2)).toBeUndefined();
    expect(refusal(() => work(1)).kind).toBe('too_much');
    const nested = Schema.readAll('', [['', '{"items": {}}']], new Limits().nesting(2));
    expect(nested.check('[1]')).toBeUndefined();
    expect(
        refusal(() =>
            Schema.readAll('', [['', '{"items": {}}']], new Limits().nesting(1)).check('[1]'),
        ).kind,
    ).toBe('too_deep');
});

/**
 * What `value` held to `schema` answers with `work` to spend: the keyword it is first off by, or
 * the kind it is refused by.
 */
function within(schema: string, value: string, work: number): string | undefined {
    try {
        return Schema.readAll('', [['', schema]], new Limits().work(work)).check(value)?.keyword;
    } catch (error) {
        return error instanceof SchemaError ? `refused ${error.kind}` : 'another error';
    }
}

test('a number held to a keyword spends its significant digits', () => {
    // One for the schema, and ten for the digits `multipleOf` divides.
    const multiple = '{"multipleOf": 1}';
    expect(within(multiple, '1234567891', 10)).toBe('refused too_much');
    expect(within(multiple, '1234567891', 11)).toBeUndefined();
    expect(within('{"multipleOf": 2}', '1234567891', 11)).toBe('multipleOf');
    // Zeros after the last digit are no digits, and zero costs one.
    expect(within(multiple, '1000000000', 2)).toBeUndefined();
    expect(within(multiple, '0', 2)).toBeUndefined();
    expect(within(multiple, '0', 1)).toBe('refused too_much');
    // Each bound asked spends them again, in the order a check asks.
    const bounded = '{"minimum": 0, "maximum": 99999}';
    expect(within(bounded, '12345', 10)).toBe('refused too_much');
    expect(within(bounded, '12345', 11)).toBeUndefined();
    expect(within(bounded, '123456', 7)).toBe('maximum');
    expect(within(bounded, '123456', 6)).toBe('refused too_much');
    const exclusive = '{"exclusiveMinimum": 0, "exclusiveMaximum": 100}';
    expect(within(exclusive, '12', 4)).toBe('refused too_much');
    expect(within(exclusive, '12', 5)).toBeUndefined();
    expect(within(exclusive, '-12', 5)).toBe('exclusiveMinimum');
    expect(within(exclusive, '120', 3)).toBe('exclusiveMaximum');
    expect(within(exclusive, '120', 2)).toBe('refused too_much');
    // A number held to no keyword of a number spends nothing for it.
    expect(within('{"type": "number"}', '1234567891', 1)).toBeUndefined();
});

test('a string compared or looked up spends its characters', () => {
    // `const`: the characters of the shorter of the two strings.
    const constant = '{"const": "abcdefghij"}';
    expect(within(constant, '"abcdefghij"', 10)).toBe('refused too_much');
    expect(within(constant, '"abcdefghij"', 11)).toBeUndefined();
    expect(within(constant, '"abc"', 4)).toBe('const');
    expect(within(constant, '"abc"', 3)).toBe('refused too_much');
    // Two kinds are one.
    expect(within(constant, '12', 2)).toBe('const');
    // `enum`: the characters of the string looked up among its strings, at least one.
    const listed = '{"enum": ["abcdefghij", 1]}';
    expect(within(listed, '"abcdefghij"', 10)).toBe('refused too_much');
    expect(within(listed, '"abcdefghij"', 11)).toBeUndefined();
    expect(within(listed, '""', 2)).toBe('enum');
    // A name of the schema looked up in the value: its characters.
    const required = '{"required": ["abcdefghij"]}';
    expect(within(required, '{"abcdefghij": 1}', 10)).toBe('refused too_much');
    expect(within(required, '{"abcdefghij": 1}', 11)).toBeUndefined();
    expect(within(required, '{}', 11)).toBe('required');
    const empty = '{"required": [""]}';
    expect(within(empty, '{"": 1}', 1)).toBe('refused too_much');
    expect(within(empty, '{"": 1}', 2)).toBeUndefined();
    // A key of the value looked up among the schema's names: its characters.
    const rest = '{"additionalProperties": {}}';
    expect(within(rest, '{"abcde": 1}', 6)).toBe('refused too_much');
    expect(within(rest, '{"abcde": 1}', 7)).toBeUndefined();
    // Two objects: the pair, then each key and each pair of members.
    const unique = '{"uniqueItems": true}';
    const twice = '[{"abc": "xy"}, {"abc": "xy"}]';
    expect(within(unique, twice, 6)).toBe('refused too_much');
    expect(within(unique, twice, 7)).toBe('uniqueItems');
    // Two numbers: the digits of the shorter; two arrays, one for the pair.
    expect(within(unique, '[[12345, 1.5], [12345, 1.5]]', 8)).toBe('refused too_much');
    expect(within(unique, '[[12345, 1.5], [12345, 1.5]]', 9)).toBe('uniqueItems');
});

test('a length is counted once as the value is read', () => {
    // Neither a string's length nor a key held as a string is spent: each was counted as the value
    // was read.
    const long = JSON.stringify('\u{1f409}'.repeat(1000));
    expect(within('{"maxLength": 999}', long, 1)).toBe('maxLength');
    expect(within('{"minLength": 1000}', long, 1)).toBeUndefined();
    const names = '{"propertyNames": {"maxLength": 999}}';
    expect(within(names, `{${long}: 1}`, 2)).toBe('maxLength');
    expect(within(names, `{${long}: 1}`, 1)).toBe('refused too_much');
    // A character past the surrogates is one, as is each half of a pair counted together.
    expect(within('{"maxLength": 1}', '"\ue000"', 1)).toBeUndefined();
    expect(within('{"maxLength": 1}', '"\ud7ff"', 1)).toBeUndefined();
});

test('what this package hands itself is refused as its own fault, in words that say so', () => {
    expect(() => resolved('no/scheme', 'a')).toThrow(
        new RangeError('"no/scheme" is no URI a reference resolves against'),
    );
    const document = parse('{"minimum": 1}');
    const index = new Index([{ name: '', uri: uriOf(''), document }], new Limits(), undefined);
    const [member] = document.root().children;
    expect(() => index.placedAt(0, member ?? document.root())).toThrow(
        new RangeError('no schema was placed at byte 12'),
    );
});

test('a schema of the wrong shape is refused at the keyword that is', () => {
    const refused = (schema: string): [string, string | undefined] => {
        const error = refusal(() => Schema.read(schema));
        return [error.kind, error.keyword];
    };
    expect(refused('{"$id": "https://a.example/b#c"}')).toEqual(['invalid', '$id']);
    expect(refused('{"$id": 1}')).toEqual(['invalid', '$id']);
    expect(refused('{"$anchor": "a!"}')).toEqual(['invalid', '$anchor']);
    expect(refused('{"allOf": {"a": {}}}')).toEqual(['invalid', 'allOf']);
    expect(refused('{"maximum": "5"}')).toEqual(['invalid', 'maximum']);
    expect(refused('{"type": {"a": "string"}}')).toEqual(['invalid', 'type']);
    expect(refused('{"multipleOf": 1234567890.123456789}')).toEqual(['too_large', 'multipleOf']);
    expect(Schema.read('{"multipleOf": 12345678.9012345678}').check('0')).toBeUndefined();
    expect(
        Schema.read('{"$anchor": "a_.-9", "$id": "https://a.example/b"}').check('1'),
    ).toBeUndefined();
});

test('a schema that reaches itself through any keyword applied in place is a cycle', () => {
    for (const schema of [
        '{"allOf": [{}, {"$ref": "#"}]}',
        '{"anyOf": [{"$ref": "#"}]}',
        '{"oneOf": [{"$ref": "#"}]}',
        '{"not": {"$ref": "#"}}',
        '{"if": {"$ref": "#"}}',
        '{"dependentSchemas": {"a": {"$ref": "#"}}}',
    ]) {
        expect(refusal(() => Schema.read(schema)).kind, schema).toBe('cycle');
    }
});

test('a schema reached many ways is walked once for a cycle', () => {
    const levels = 40;
    const defs = Object.fromEntries(
        Array.from({ length: levels }, (_, at) => [
            `d${at}`,
            at === levels - 1
                ? {}
                : { allOf: [{ $ref: `#/$defs/d${at + 1}` }, { $ref: `#/$defs/d${at + 1}` }] },
        ]),
    );
    const started = performance.now();
    expect(Schema.read(JSON.stringify({ $defs: defs, $ref: '#/$defs/d0' }))).toBeInstanceOf(Schema);
    expect(performance.now() - started).toBeLessThan(5_000);
});

test('two values are the same only where both are objects or lists, part for part', () => {
    expect(same(1, {})).toBe(false);
    expect(same({}, 1)).toBe(false);
    expect(same({}, null)).toBe(false);
    expect(same('', {})).toBe(false);
    expect(
        isStrings({
            kind: 'enum',
            values: [
                { kind: 'string', text: 'a' },
                { kind: 'number', written: '1' },
            ],
        }),
    ).toBe(false);
});

test('a change inside a variant, a typed rest, a tuple or a nullable type is found', () => {
    const changes = (before: string, after: string): unknown[] =>
        compare(Schema.read(before).model(), Schema.read(after).model()).map((change) => [
            change.at,
            change.what,
        ]);
    const variant = (tag: string, x: string): string =>
        `{"$defs": {"S": {"oneOf": [{"type": "object", "properties": {"${tag}": {"const": "a"}, "x": ${x}}, "required": ["${tag}"]}, {"type": "object", "properties": {"${tag}": {"const": "b"}}, "required": ["${tag}"]}]}}}`;
    const string = '{"type": "string"}';
    const integer = '{"type": "integer"}';
    expect(changes(variant('k', string), variant('k', integer))).toEqual([['S(a).x', 'retyped']]);
    expect(changes(variant('k', string), variant('t', string))).toEqual([['S', 'retyped']]);
    const rest = (type: string): string =>
        `{"$defs": {"S": {"type": "object", "properties": {"a": {}}, "additionalProperties": ${type}}}}`;
    expect(changes(rest(string), rest(integer))).toEqual([['S{}', 'retyped']]);
    expect(changes(rest('false'), rest(string))).toEqual([['S', 'opened']]);
    const tuple = (items: string): string => `{"$defs": {"S": {"prefixItems": [${items}]}}}`;
    expect(changes(tuple(string), tuple(`${string}, ${string}`))).toEqual([['S', 'retyped']]);
    const alias = (type: string): string => `{"$defs": {"S": ${type}}}`;
    expect(changes(alias('{"type": ["string", "null"]}'), alias(integer))).toEqual([
        ['S', 'no_longer_nullable'],
        ['S', 'retyped'],
    ]);
    expect(changes(alias(string), alias('{"type": ["integer", "null"]}'))).toEqual([
        ['S', 'now_nullable'],
        ['S', 'retyped'],
    ]);
    expect(changes(alias('{"type": "number"}'), alias(string))).toEqual([['S', 'retyped']]);
    expect(changes(alias(string), alias('{"type": "number"}'))).toEqual([['S', 'retyped']]);
    expect(changes(alias('{"enum": ["a"]}'), alias(integer))).toEqual([['S', 'retyped']]);
});

test('the options of an untagged union are told apart by keys that are theirs alone', () => {
    const added = (options: string, more: string): unknown[] =>
        compare(
            Schema.read(`{"anyOf": [${options}]}`).model(),
            Schema.read(`{"anyOf": [${options}, ${more}]}`).model(),
        ).map(({ what }) => what);
    const keyed = (name: string): string =>
        `{"type": "object", "properties": {"${name}": {"type": "string"}}, "required": ["${name}"], "additionalProperties": false}`;
    const both = `${keyed('a')}, ${keyed('d')}`;
    expect(added(both, keyed('b'))).toEqual(['added']);
    // A closed set of numbers, and an object of two members, are told from nothing.
    expect(added(both, '{"enum": [1, 2]}')).not.toEqual(['added']);
    const two =
        '{"type": "object", "properties": {"b": {"type": "string"}, "c": {"type": "string"}}, "required": ["b", "c"], "additionalProperties": false}';
    expect(added(both, two)).not.toEqual(['added']);
});

test('a refusal of the json package that says no part of itself is said whole', () => {
    const refused = SchemaError.json(
        {
            kind: 'syntax',
            at: 3,
            line: 2,
            message: 'line 2: it is wrong',
            said: { id: 'acme.wrong', given: [] },
        } as unknown as Parameters<typeof SchemaError.json>[0],
        undefined,
        new Limits(),
    );
    expect([refused.line, refused.offset]).toEqual([2, 3]);
    expect(refused.message).toContain('it is wrong');
    // Made with no line, it is on the first.
    expect(new SchemaError('invalid', { offset: 3 }).line).toBe(1);
});
