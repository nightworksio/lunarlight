// The model of what a schema says, as the Rust crate reads it: the cases of its tests of a union, a
// tag and a map that `vectors/schema/model/` does not hold.

import { expect, test } from 'vitest';

import {
    type Field,
    Schema,
    SchemaError,
    type Shape,
    type Struct,
    type Type,
} from '../src/index.ts';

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
