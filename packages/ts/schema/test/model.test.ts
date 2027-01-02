// The model of what a schema says, as the Rust crate reads it: the cases of its tests of a union, a
// tag and a map that `vectors/schema/model/` does not hold.

import { expect, test } from 'vitest';

import {
    compare,
    type Field,
    Limits,
    type Model,
    Schema,
    SchemaError,
    type Shape,
    type Struct,
    type Type,
} from '../src/index.ts';
import { weight } from '../src/modelled.ts';

function entry(schema: string): Type {
    return Schema.read(schema).model().entry();
}

/** The kind, place and keyword of what reading the model of `schema` refuses. */
function refused(schema: string): [string, string, string | undefined] {
    try {
        Schema.read(schema).model();
    } catch (error) {
        if (error instanceof SchemaError) {
            return [error.kind, error.at, error.keyword];
        }
        throw error;
    }
    throw new Error('nothing was refused');
}

const STRING: Type = { kind: 'string', format: undefined };
const INTEGER: Type = { kind: 'integer', format: undefined };
const ANY: Type = { kind: 'any' };

function inline(shape: Shape): Type {
    return { kind: 'inline', shape };
}

function struct(fields: Field[], rest: Struct['rest'] = { kind: 'open' }): Type {
    return inline({ kind: 'struct', fields, rest });
}

function field(name: string, type: Type, required: boolean): Field {
    return { name, type, required, doc: undefined };
}

function words(...values: string[]): Type {
    return { kind: 'enum', values: values.map((text) => ({ kind: 'string', text })) };
}

test('what says nothing of a type is any, wherever it stands', () => {
    expect(entry('true')).toEqual(ANY);
    expect(entry('{"additionalProperties": true}')).toEqual({ kind: 'map', value: ANY });
    expect(entry('{"anyOf": [true, {"type": "string"}]}')).toEqual(
        inline({ kind: 'untagged', options: [ANY, STRING] }),
    );
    expect(
        entry(
            '{"oneOf": [{"$ref": "#/$defs/A"}, {"$ref": "#/$defs/B"}, {"$ref": "#/$defs/T"}],' +
                ' "$defs": {"A": {"type": "string"}, "B": {"properties": {"x": {}}}, "T": true}}',
        ),
    ).toEqual(
        inline({
            kind: 'untagged',
            options: [
                { kind: 'named', name: 'A' },
                { kind: 'named', name: 'B' },
                { kind: 'named', name: 'T' },
            ],
        }),
    );
});

test('an object of no field but closed is a struct, and a value of two types is either', () => {
    expect(entry('{"type": "object", "additionalProperties": false}')).toEqual(
        struct([], { kind: 'closed' }),
    );
    expect(entry('{"type": ["integer", "string"]}')).toEqual(
        inline({ kind: 'untagged', options: [STRING, INTEGER] }),
    );
});

test('a union of anyOf reads as one of oneOf, and a null option alone is null', () => {
    expect(entry('{"anyOf": [{"type": "string"}, {"type": "null"}, {"type": "boolean"}]}')).toEqual(
        {
            kind: 'nullable',
            inner: inline({ kind: 'untagged', options: [STRING, { kind: 'boolean' }] }),
        },
    );
    expect(entry('{"oneOf": [{"type": "null"}]}')).toEqual({ kind: 'null' });
    expect(entry('{"anyOf": [{"const": "a"}, {"const": "a"}]}')).toEqual(words('a'));
});

test('what a union cannot be read as is refused by its name', () => {
    expect(refused('{"oneOf": [{}], "anyOf": [{}]}')).toEqual(['unmodelled', '/anyOf', 'anyOf']);
    expect(refused('{"properties": {"a": {}}, "anyOf": [true]}')).toEqual([
        'unmodelled',
        '/anyOf',
        'anyOf',
    ]);
    expect(refused('{"oneOf": [{"type": "null", "not": {}}, {"type": "string"}]}')).toEqual([
        'unmodelled',
        '/oneOf/0/not',
        'not',
    ]);
});

test('the fields beside a union replace a branch’s own, and join each branch tagged or not', () => {
    expect(
        entry(
            '{"properties": {"kind": {"type": "string"}, "title": {"type": "string"}},' +
                ' "required": ["kind"], "oneOf": [' +
                '{"properties": {"kind": {"const": "a"}}},' +
                ' {"properties": {"kind": {"const": "b"}, "size": {"type": "integer"}}}]}',
        ),
    ).toEqual(
        inline({
            kind: 'tagged',
            tag: 'kind',
            variants: [
                {
                    value: 'a',
                    doc: undefined,
                    fields: { fields: [field('title', STRING, false)], rest: { kind: 'open' } },
                },
                {
                    value: 'b',
                    doc: undefined,
                    fields: {
                        fields: [field('title', STRING, false), field('size', INTEGER, false)],
                        rest: { kind: 'open' },
                    },
                },
            ],
        }),
    );
    expect(
        entry(
            '{"properties": {"a": {"type": "string"}}, "required": ["a"], "anyOf": [' +
                '{"properties": {"b": {"type": "integer"}}},' +
                ' {"properties": {"c": {}}, "additionalProperties": false}]}',
        ),
    ).toEqual(
        inline({
            kind: 'untagged',
            options: [
                struct([field('a', STRING, true), field('b', INTEGER, false)]),
                struct([field('a', STRING, true), field('c', ANY, false)], { kind: 'closed' }),
            ],
        }),
    );
});

test('a tag is a string constant each branch holds and requires, as const or one enum value', () => {
    expect(
        entry(
            '{"oneOf": [{"properties": {"kind": {"enum": ["a"]}}, "required": ["kind"]},' +
                ' {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}]}',
        ),
    ).toEqual(
        inline({
            kind: 'tagged',
            tag: 'kind',
            variants: ['a', 'b'].map((value) => ({
                value,
                doc: undefined,
                fields: { fields: [], rest: { kind: 'open' } },
            })),
        }),
    );
    const kindOf = (type: Type): Type => struct([field('kind', type, true)]);
    // A branch that requires the name and holds nothing under it tags nothing.
    expect(
        entry(
            '{"oneOf": [{"properties": {"kind": {"const": "a"}}, "required": ["kind"]},' +
                ' {"required": ["kind"]}]}',
        ),
    ).toEqual(inline({ kind: 'untagged', options: [kindOf(words('a')), ANY] }));
    // Nor does one that holds any value under it, or a number.
    expect(
        entry(
            '{"oneOf": [{"properties": {"kind": true}, "required": ["kind"]},' +
                ' {"properties": {"kind": {"const": "b"}}, "required": ["kind"]}]}',
        ),
    ).toEqual(inline({ kind: 'untagged', options: [kindOf(ANY), kindOf(words('b'))] }));
    const number = (written: string): Type => ({
        kind: 'enum',
        values: [{ kind: 'number', written }],
    });
    expect(
        entry(
            '{"oneOf": [{"properties": {"kind": {"const": 1}}, "required": ["kind"]},' +
                ' {"properties": {"kind": {"const": 2}}, "required": ["kind"]}]}',
        ),
    ).toEqual(inline({ kind: 'untagged', options: [kindOf(number('1')), kindOf(number('2'))] }));
});

/** The names of the types of the one document `name`, which says `schema`. */
function named(name: string, schema: string): string[] {
    return Schema.readAll(name, [[name, schema]])
        .model()
        .definitions()
        .map((definition) => definition.name);
}

/** A branch of a union that holds `value` under `k`, requires it, and says `more` beside. */
function branch(value: string, more = ''): string {
    return `{"type": "object", "properties": {"k": {"const": "${value}"}}, "required": ["k"]${more}}`;
}

test('every keyword that has no place in a type is refused by its name', () => {
    for (const [keyword, value] of [
        ['not', '{}'],
        ['if', '{}'],
        ['then', '{}'],
        ['else', '{}'],
        ['contains', '{}'],
        ['minContains', '1'],
        ['maxContains', '1'],
        ['patternProperties', '{"a": {}}'],
        ['propertyNames', '{}'],
        ['dependentSchemas', '{"a": {}}'],
        ['dependentRequired', '{"a": ["b"]}'],
    ]) {
        expect(refused(`{"${keyword}": ${value}}`), keyword).toEqual([
            'unmodelled',
            `/${keyword}`,
            keyword,
        ]);
    }
});

test('a reference beside any keyword that says what a value is says it twice', () => {
    for (const [keyword, value] of [
        ['type', '"string"'],
        ['const', '"a"'],
        ['enum', '["a"]'],
        ['properties', '{}'],
        ['additionalProperties', '{}'],
        ['items', '{}'],
        ['prefixItems', '[{}]'],
        ['allOf', '[{}]'],
        ['anyOf', '[{}]'],
        ['oneOf', '[{}]'],
    ]) {
        expect(
            refused(`{"$defs": {"A": {}}, "$ref": "#/$defs/A", "${keyword}": ${value}}`),
            keyword,
        ).toEqual(['unmodelled', '/$ref', '$ref']);
    }
});

test('a document of definitions and what says nothing of a value is no type of its own', () => {
    const defs = '"$defs": {"A": {"type": "string"}}';
    for (const [keyword, value] of [
        ['$schema', '"https://json-schema.org/draft/2020-12/schema"'],
        ['$id', '"https://a.example/doc.json"'],
        ['$anchor', '"a"'],
        ['$comment', '"c"'],
        ['title', '"t"'],
        ['description', '"d"'],
    ]) {
        expect(named('doc.json', `{${defs}, "${keyword}": ${value}}`), keyword).toEqual(['A']);
    }
    expect(named('doc.json', `{${defs}, "type": "object"}`)).toEqual(['A', 'doc']);
    expect(named('a/pet.v1.json', '{"type": "string"}')).toEqual(['pet.v1']);
    expect(named('pet', '{"type": "string"}')).toEqual(['pet']);
    expect(named('.pet', '{"type": "string"}')).toEqual(['.pet']);
});

test('a type is documented by its description, or its title where it has none', () => {
    const model = Schema.read('{"$defs": {"A": {"title": "T", "type": "string"}}}').model();
    expect(model.definition('A')?.doc).toBe('T');
    const both = Schema.read(
        '{"$defs": {"A": {"description": "D", "title": "T", "type": "string"}}}',
    );
    expect(both.model().definition('A')?.doc).toBe('D');
});

test('a constant that is no scalar, a list of items alone and a number or integer are read so', () => {
    expect(refused('{"const": [1]}')).toEqual(['unmodelled', '/const', 'const']);
    expect(entry('{"items": {"type": "string"}}')).toEqual({ kind: 'list', item: STRING });
    expect(entry('{"type": ["number", "integer"]}')).toEqual({
        kind: 'number',
        format: undefined,
    });
    expect(entry('{"properties": {"a": {}}, "additionalProperties": true}')).toEqual(
        struct([field('a', ANY, false)]),
    );
    const tight = new Limits().nesting(1);
    expect(
        Schema.readAll('', [['', '{"additionalProperties": true}']], tight)
            .model()
            .entry(),
    ).toEqual({ kind: 'map', value: ANY });
});

test('a null option says no more than its type, its words aside', () => {
    expect(
        entry('{"oneOf": [{"type": "string"}, {"type": "null", "description": "none"}]}'),
    ).toEqual({ kind: 'nullable', inner: STRING });
});

test('a branch that reads as more than an object tags nothing', () => {
    const kindOf = (other: string): string =>
        (entry(`{"oneOf": [${branch('a')}, ${other}]}`) as { shape: Shape }).shape.kind;
    expect(kindOf(branch('b'))).toBe('tagged');
    for (const more of [
        ', "anyOf": [{}, {"type": "object"}]',
        ', "oneOf": [{}, {"type": "object"}]',
        ', "enum": ["x"]',
        ', "const": "x"',
    ]) {
        expect(kindOf(branch('b', more)), more).toBe('untagged');
    }
    expect(kindOf(branch('b').replace('"object"', '["object", "null"]'))).toBe('untagged');
    const bare = '{"properties": {"k": {"const": "a"}}, "required": ["k"]}';
    expect((entry(`{"oneOf": [${bare}, ${branch('b')}]}`) as { shape: Shape }).shape.kind).toBe(
        'tagged',
    );
    expect(
        entry(
            '{"type": "object", "properties": {"k": {"const": "a"}}, "required": ["k"], "oneOf": [{"allOf": [{}]}]}',
        ),
    ).toEqual(struct([field('k', words('a'), true)]));
});

test('an option that holds no keywords keeps its place among the branches', () => {
    const options = (schema: string): string[] =>
        (
            (entry(schema) as { shape: Shape }).shape as Extract<Shape, { kind: 'untagged' }>
        ).options.map((one) => one.kind);
    expect(options(`{"oneOf": [true, ${branch('a')}, ${branch('b')}]}`)).toEqual([
        'any',
        'inline',
        'inline',
    ]);
    expect(
        options(
            `{"$defs": {"T": true}, "oneOf": [{"$ref": "#/$defs/T"}, ${branch('a')}, ${branch('b')}]}`,
        ),
    ).toEqual(['named', 'inline', 'inline']);
});

test('what the schema beside a union requires is a branch’s only where it joins its fields', () => {
    const loose = (value: string): string =>
        `{"type": "object", "properties": {"k": {"const": "${value}"}}}`;
    const kind = (schema: string): string => (entry(schema) as { shape: Shape }).shape.kind;
    expect(kind(`{"required": ["k"], "oneOf": [${loose('a')}, ${loose('b')}]}`)).toBe('untagged');
    expect(
        kind(
            `{"properties": {"x": {}}, "required": ["k"], "oneOf": [${loose('a')}, ${loose('b')}]}`,
        ),
    ).toBe('tagged');
});

test('a branch is read through references alone, and stops at one that says more', () => {
    const zz =
        '{"type": "object", "properties": {"k": {"const": "y"}, "bad": {"not": {}}}, "required": ["k"]}';
    expect(
        refused(
            `{"$defs": {"A": {"oneOf": [{"$ref": "#/$defs/Z"}, ${branch('x')}]}, "Z": {"$ref": "#/$defs/Zz", "type": "object"}, "Zz": ${zz}}}`,
        ),
    ).toEqual(['unmodelled', '/$defs/Z/$ref', '$ref']);
    // A branch that stops at a reference that says more reads as no object, and tags nothing.
    expect(
        refused(
            `{"$defs": {"A": {"oneOf": [{"$ref": "#/$defs/Z"}, ${branch('x')}]}, "Z": {"$ref": "#/$defs/Zz", "type": "object", "properties": {"k": {"const": "y"}, "bad": {"not": {}}}, "required": ["k"]}, "Zz": {}}}`,
        ),
    ).toEqual(['unmodelled', '/$defs/Z/$ref', '$ref']);
});

/** The type of `schema` read within `limits`, or the kind and place it is refused by. */
function within(schema: string, limits: Limits): Type | [string, string] {
    try {
        return Schema.readAll('', [['', schema]], limits)
            .model()
            .entry();
    } catch (error) {
        if (error instanceof SchemaError) {
            return [error.kind, error.at];
        }
        throw error;
    }
}

/**
 * Sixty schemas written in place, each referring to the next twice: a type for each way down would
 * be two to the fifty-ninth.
 */
function doubling(): string {
    const levels = Array.from({ length: 59 }, (_, level) => {
        const next = `{"$ref": "#/properties/l${level + 1}"}`;
        return `"l${level}": {"properties": {"a": ${next}, "b": ${next}}}`;
    });
    levels.push('"l59": {"type": "string"}');
    return `{"properties": {${levels.join(', ')}}}`;
}

test('a schema reached in place many ways is read once and its copies spent', () => {
    expect(within(doubling(), new Limits().work(100_000))).toEqual(['too_much', '']);
    // One for each schema read, two for each field, `a` or `b`, and a type's weight where it is
    // kept and where it is written again: `#/properties/b` is read once and written twice.
    const twice = '{"properties": {"a": {"$ref": "#/properties/b"}, "b": {"type": "string"}}}';
    expect(within(twice, new Limits().work(16))).toEqual(['too_much', '']);
    expect(within(twice, new Limits().work(17))).toEqual(
        struct([field('a', STRING, false), field('b', STRING, false)]),
    );
    // A field's doc is spent with its name, each character one.
    const documented = '{"properties": {"ab": {"description": "é d"}}}';
    expect(within(documented, new Limits().work(16))).toEqual(['too_much', '']);
    expect(within(documented, new Limits().work(17))).toEqual(
        struct([{ name: 'ab', type: ANY, required: false, doc: 'é d' }]),
    );
});

test('a type written again is held to the nesting where it is written', () => {
    // `c` is read one deep and reaches one deeper; `d` reaches it two deeper than itself, through
    // `e`; `f` reaches `d` one deeper again.
    const schema = `{"properties": {
        "c": {"properties": {"x": {}}},
        "d": {"properties": {"e": {"$ref": "#/properties/c"}, "g": {}}},
        "f": {"$ref": "#/properties/d"}
    }}`;
    const at = (nesting: number): Type | [string, string] =>
        within(schema, new Limits().nesting(nesting));
    expect(at(3)).toEqual(['too_deep', '/properties/c']);
    expect(at(4)).toEqual(['too_deep', '/properties/c/properties/x']);
    expect(at(5)).toEqual(['too_deep', '/properties/c/properties/x']);
    const c = struct([field('x', ANY, false)]);
    const d = struct([field('e', c, false), field('g', ANY, false)]);
    expect(at(6)).toEqual(
        struct([field('c', c, false), field('d', d, false), field('f', d, false)]),
    );
});

test('a type weighs each type, field, variant and constant, and each character', () => {
    expect(weight(ANY)).toBe(1);
    expect(weight({ kind: 'null' })).toBe(1);
    expect(weight({ kind: 'boolean' })).toBe(1);
    expect(weight({ kind: 'string', format: 'date' })).toBe(5);
    expect(weight(INTEGER)).toBe(1);
    expect(weight({ kind: 'number', format: 'é' })).toBe(2);
    expect(
        weight({
            kind: 'enum',
            values: [
                { kind: 'null' },
                { kind: 'bool', value: true },
                { kind: 'number', written: '12' },
                { kind: 'string', text: 'abc' },
            ],
        }),
    ).toBe(10);
    expect(weight({ kind: 'list', item: STRING })).toBe(2);
    expect(weight({ kind: 'map', value: ANY })).toBe(2);
    expect(weight({ kind: 'nullable', inner: { kind: 'boolean' } })).toBe(2);
    expect(weight({ kind: 'tuple', items: [ANY, { kind: 'null' }] })).toBe(3);
    expect(weight({ kind: 'named', name: 'ab' })).toBe(3);
    expect(
        weight(
            struct([{ name: 'ab', type: ANY, required: true, doc: 'xyz' }], {
                kind: 'typed',
                type: { kind: 'null' },
            }),
        ),
    ).toBe(9);
    expect(weight(struct([], { kind: 'open' }))).toBe(1);
    expect(weight(struct([], { kind: 'closed' }))).toBe(1);
    expect(
        weight(
            inline({
                kind: 'tagged',
                tag: 'kind',
                variants: [
                    { value: 'a', doc: 'd', fields: { fields: [], rest: { kind: 'open' } } },
                    {
                        value: 'bc',
                        doc: undefined,
                        fields: { fields: [field('x', ANY, false)], rest: { kind: 'closed' } },
                    },
                ],
            }),
        ),
    ).toBe(14);
    expect(weight(inline({ kind: 'untagged', options: [ANY, { kind: 'null' }] }))).toBe(3);
    expect(weight(inline({ kind: 'alias', type: { kind: 'boolean' } }))).toBe(2);
});

test('an option marked a secret keeps the key it is told apart by', () => {
    const option = (key: string, mark: object = {}): object => ({
        properties: { [key]: {} },
        required: [key],
        ...mark,
    });
    const union = (...oneOf: object[]): Model =>
        Schema.readAll('', [['', JSON.stringify({ oneOf })]], new Limits(), 'x-secret').model();
    const mark = { 'x-secret': true };
    const changes = compare(
        union(option('a'), option('b')),
        union(option('c', mark), option('b'), option('a', mark)),
    );
    expect(changes.map(({ at, what }) => [at, what])).toEqual([['#|c', 'added']]);
});

test('who may see a value is no change of what it is, and what it is changes as any does', () => {
    const marked = (schema: unknown): Model =>
        Schema.readAll('', [['', JSON.stringify(schema)]], new Limits(), 'x-secret').model();
    const of = (mark: object): Model =>
        marked({
            $defs: {
                Token: { type: 'string', ...mark },
                Login: { type: 'object', properties: { user: { type: 'string' } }, ...mark },
                App: {
                    type: 'object',
                    properties: {
                        keys: { type: 'array', items: { type: 'string', ...mark } },
                        kind: { type: ['string', 'null'], ...mark },
                    },
                    additionalProperties: { type: 'integer', ...mark },
                },
            },
        });
    const [plainly, secretly] = [of({}), of({ 'x-secret': true })];
    expect(compare(plainly, secretly)).toEqual([]);
    expect(compare(secretly, plainly)).toEqual([]);

    const variant = (more: object): Model =>
        marked({
            oneOf: [
                {
                    type: 'object',
                    properties: { kind: { const: 'a' } },
                    required: ['kind'],
                    ...more,
                },
            ],
        });
    const [open, secret] = [variant({}), variant({ 'x-secret': true })];
    expect(open.entry()).not.toEqual(secret.entry());
    expect(compare(open, secret)).toEqual([]);
    expect(compare(secret, open)).toEqual([]);
    const rest = { additionalProperties: { type: 'string' } };
    expect(compare(open, variant({ 'x-secret': true, ...rest }))).not.toEqual([]);
    expect(compare(variant({ 'x-secret': true, ...rest }), open)).not.toEqual([]);
    expect(compare(open, variant(rest))).not.toEqual([]);

    const set = { Set: { enum: ['x'], 'x-secret': true } };
    const field = (type: object): Model =>
        marked({ $defs: set, properties: { a: { ...type, 'x-secret': true } } });
    const told = (before: object, after: object): string[] =>
        compare(field(before), field(after)).map((change) => change.what);
    expect(told({ type: 'string' }, { enum: ['x'] })).toEqual(['narrowed']);
    expect(told({ enum: ['x'] }, { type: 'string' })).toEqual(['widened']);
    expect(told({ type: 'string' }, { $ref: '#/$defs/Set' })).toEqual(['narrowed']);

    const any = { additionalProperties: { 'x-secret': true } };
    const gone = compare(
        marked({ properties: { a: {} }, ...any }),
        marked({ properties: { b: {} }, ...any }),
    );
    expect(gone[0]?.breaksWriter).toBe(false);
});
