// Every place a value is off its schema, as the Rust crate's walk finds them: each case here is one
// the crate's own tests hold, so that both walks are held to one order, one reason a place, and one
// bound.
import { expect, test } from 'vitest';

import { assertingFormats } from '../src/formats.ts';
import { type Every, Limits, Schema, SchemaError } from '../src/index.ts';
import { refusal } from './refusal.ts';

/** The pointer and the keyword of each place of `every`. */
function named(every: Every): [string, string][] {
    return every.places.map((unmet) => [unmet.pointer, unmet.failure.keyword]);
}

/** Every place `value` is off `schema`, at most sixteen: each its pointer and its keyword. */
function places(schema: string, value: string): [string, string][] {
    return named(Schema.read(schema).checkEvery(value, 16));
}

/** A person, whose name and email have to be there. */
const PERSON = `{
    "type": "object",
    "required": ["name", "email"],
    "properties": {"age": {"minimum": 0}, "name": {"type": "string"}}
}`;

test('a value that meets its schema is off at no place', () => {
    const every = Schema.read(PERSON).checkEvery(
        '{"name": "Ada", "email": "a@b.example", "age": 36}',
        16,
    );
    expect(every.places).toEqual([]);
    expect(every.cut).toBe(false);
    expect(every.holds).toBe(true);
    expect(places('true', '1')).toEqual([]);
    expect(places('{"type": "null"}', 'null')).toEqual([]);
});

test('each place is named by its pointer, with its keyword, its place and its bytes', () => {
    const every = Schema.read(PERSON).checkEvery('{"age": -1}', 16);
    expect(named(every)).toEqual([
        ['/name', 'required'],
        ['/email', 'required'],
        ['/age', 'minimum'],
    ]);
    expect(every.cut).toBe(false);
    expect(every.holds).toBe(false);
    const [name, , age] = every.places;
    expect(name?.failure.at).toBe('/required');
    expect(name?.failure.span).toEqual([0, 11]);
    expect(age?.failure.at).toBe('/properties/age/minimum');
    expect(age?.failure.span).toEqual([8, 10]);
});

test('a place shows its failure and never the keys of the value', () => {
    const every = Schema.read('{"additionalProperties": false}').checkEvery('{"hunter2": 1}', 16);
    const [unmet] = every.places;
    expect(unmet?.pointer).toBe('/hunter2');
    expect(unmet?.toString()).toBe(
        'the value at bytes 12..13 does not meet `false` at "/additionalProperties" in ""',
    );
    expect(unmet?.toJSON()).toEqual({ pointerBytes: 8, failure: unmet?.failure });
    expect(Object.keys(unmet ?? {})).toEqual(['failure']);
    expect(JSON.stringify(every)).not.toContain('hunter2');
    const wide = Schema.read('{"additionalProperties": false}').checkEvery('{"é": 1}', 16);
    expect(wide.places[0]?.toJSON().pointerBytes).toBe(3);
});

/** How many places `value` is off `schema`, checked with `work` to spend, or the kind refused. */
function spent(schema: string, value: string, work: number): number | string {
    const read = Schema.readAll('', [['', schema]], new Limits().work(work));
    try {
        return read.checkEvery(value, 16).places.length;
    } catch (error) {
        return error instanceof SchemaError ? error.kind : 'another error';
    }
}

test('a member looked up spends its key', () => {
    // The schema itself is one, and each name it looks up its characters, at least one.
    const required = '{"required": ["a"]}';
    expect(spent(required, '{"a": 1}', 1)).toBe('too_much');
    expect(spent(required, '{"a": 1}', 2)).toBe(0);
    const named = '{"properties": {"a": false}}';
    expect(spent(named, '{}', 1)).toBe('too_much');
    expect(spent(named, '{}', 2)).toBe(0);
    const needs = '{"dependentRequired": {"a": ["b"]}}';
    expect(spent(needs, '{"a": 1, "b": 2}', 2)).toBe('too_much');
    expect(spent(needs, '{"a": 1, "b": 2}', 3)).toBe(0);
    const long = '{"required": ["abcdefghij"]}';
    expect(spent(long, '{}', 10)).toBe('too_much');
    // And `/abcdefghij`.
    expect(spent(long, '{}', 11)).toBe('too_much');
    expect(spent(long, '{}', 22)).toBe(1);
    // A key of the value, among the schema's names, and the schema of what is left: five, one,
    // and `/abcde` where it is off.
    const rest = '{"additionalProperties": false}';
    expect(spent(rest, '{"abcde": 1}', 12)).toBe('too_much');
    expect(spent(rest, '{"abcde": 1}', 13)).toBe(1);
    // A number, its digits for each keyword it is held to.
    const number = '{"multipleOf": 1, "maximum": 1e10}';
    expect(spent(number, '1234567891', 20)).toBe('too_much');
    expect(spent(number, '1234567891', 21)).toBe(0);
    const schemas = '{"dependentSchemas": {"a": false}}';
    expect(spent(schemas, '{}', 1)).toBe('too_much');
    expect(spent(schemas, '{}', 2)).toBe(0);
});

test('a pointer written is work spent by its bytes', () => {
    const items = '{"items": {"type": "string"}}';
    expect(spent(items, '[1]', 3)).toBe('too_much');
    expect(spent(items, '[1]', 4)).toBe(1);
    expect(spent(items, '[1]', 5)).toBe(1);
    expect(spent(items, '["a"]', 2)).toBe(0);
    const closed = '{"additionalProperties": false}';
    expect(spent(closed, '{"é": 1}', 5)).toBe('too_much');
    expect(spent(closed, '{"é": 1}', 6)).toBe(1);
    expect(spent(closed, '{"a/b": 1}', 9)).toBe('too_much');
    expect(spent(closed, '{"a/b": 1}', 10)).toBe(1);
    const twice = '{"items": {"type": "string", "allOf": [{"type": "boolean"}]}}';
    expect(spent(twice, '[1]', 6)).toBe('too_much');
    expect(spent(twice, '[1]', 7)).toBe(1);
});

test('the value itself is the empty pointer', () => {
    expect(places('{"type": "string"}', '1')).toEqual([['', 'type']]);
    expect(places('false', '1')).toEqual([['', 'false']]);
});

test('the check stops at the first place past the count asked for', () => {
    const schema = Schema.read(PERSON);
    const asked = (most: number): [number, boolean, boolean] => {
        const every = schema.checkEvery('{"age": -1}', most);
        return [every.places.length, every.cut, every.holds];
    };
    expect(asked(4)).toEqual([3, false, false]);
    expect(asked(3)).toEqual([3, false, false]);
    expect(asked(2)).toEqual([2, true, false]);
    expect(asked(0)).toEqual([0, true, false]);
    const nested = Schema.read('{"items": {"items": {"type": "string"}}}');
    const every = nested.checkEvery('[[1, 2], [3]]', 1);
    expect(named(every)).toEqual([['/0/0', 'type']]);
    expect(every.cut).toBe(true);
});

test('a place has one reason, the first found, and counts once', () => {
    const schema = Schema.read('{"minLength": 5, "allOf": [{"pattern": "^a"}, {"maxLength": 0}]}');
    const every = schema.checkEvery('"b"', 1);
    expect(named(every)).toEqual([['', 'minLength']]);
    expect(every.cut).toBe(false);
});

test("a value's own keywords are asked in one order", () => {
    const cases: [string, string, string][] = [
        ['{"enum": [2], "minimum": 5}', '1', 'enum'],
        ['{"const": 1}', 'null', 'const'],
        ['{"minimum": 5}', '1', 'minimum'],
        ['{"minimum": 5, "not": {}}', '1', 'minimum'],
        ['{"maxLength": 1, "not": {}}', '"ab"', 'maxLength'],
        ['{"maxItems": 0, "contains": false}', '[1]', 'maxItems'],
        ['{"contains": {"type": "string"}, "not": {}}', '[1]', 'contains'],
        ['{"maxProperties": 0, "not": {}}', '{"a": 1}', 'maxProperties'],
        ['{"not": {}}', 'true', 'not'],
        ['{"anyOf": [false]}', '1', 'anyOf'],
        ['{"oneOf": [true, true]}', '1', 'oneOf'],
    ];
    for (const [schema, value, keyword] of cases) {
        expect(places(schema, value), schema).toEqual([['', keyword]]);
    }
});

test("a format that asserts is the last of a value's own keywords", () => {
    const alone = assertingFormats(Schema.read('{"format": "ipv4"}'));
    expect(named(alone.checkEvery('"no address"', 16))).toEqual([['', 'format']]);
    const after = assertingFormats(Schema.read('{"format": "ipv4", "not": {}}'));
    expect(named(after.checkEvery('"no address"', 16))).toEqual([['', 'not']]);
    expect(places('{"format": "ipv4"}', '"no address"')).toEqual([]);
});

test('a value off by its own keyword is walked into all the same', () => {
    expect(places('{"minItems": 3, "items": {"type": "string"}}', '[1]')).toEqual([
        ['', 'minItems'],
        ['/0', 'type'],
    ]);
    expect(
        places('{"minProperties": 2, "properties": {"a": {"type": "string"}}}', '{"a": 1}'),
    ).toEqual([
        ['', 'minProperties'],
        ['/a', 'type'],
    ]);
});

test('each item is held to the schema of its place', () => {
    const both =
        '{"prefixItems": [{"type": "string"}, {"type": "number"}], "items": {"type": "boolean"}}';
    expect(places(both, '["a", "b", 1, true]')).toEqual([
        ['/1', 'type'],
        ['/2', 'type'],
    ]);
    expect(places('{"prefixItems": [{"type": "string"}]}', '[1, 2]')).toEqual([['/0', 'type']]);
    expect(places('{"items": {"type": "string"}}', '[1, "a", 2]')).toEqual([
        ['/0', 'type'],
        ['/2', 'type'],
    ]);
});

test('a pointer names each step into the value, and escapes it', () => {
    const nested = '{"properties": {"list": {"items": {"properties": {"n": {"type": "number"}}}}}}';
    expect(places(nested, '{"list": [{"n": 1}, {"n": "x"}]}')).toEqual([['/list/1/n', 'type']]);
    expect(places('{"additionalProperties": false}', '{"a/b~c": 1}')).toEqual([
        ['/a~1b~0c', 'false'],
    ]);
});

test('a member is held to what names it, a pattern that finds it, or the rest', () => {
    expect(
        places(
            '{"patternProperties": {"^x": {"type": "number"}, "a$": {"minLength": 2}}}',
            '{"xa": "s", "y": "s", "xb": 1, "ya": "s"}',
        ),
    ).toEqual([
        ['/xa', 'type'],
        ['/ya', 'minLength'],
    ]);
    const closed =
        '{"properties": {"a": {}}, "patternProperties": {"^x": {}}, "additionalProperties": false}';
    expect(places(closed, '{"a": 1, "xa": 1, "b": 1, "c": 2}')).toEqual([
        ['/b', 'false'],
        ['/c', 'false'],
    ]);
    expect(places('{"properties": {"a": {"type": "string"}}}', '{"b": 1}')).toEqual([]);
});

test("a key off its schema is its member's place", () => {
    const schema = Schema.read('{"propertyNames": {"maxLength": 1}}');
    const every = schema.checkEvery('{"c": 1, "ab": 2, "de": 3}', 16);
    expect(named(every)).toEqual([
        ['/ab', 'maxLength'],
        ['/de', 'maxLength'],
    ]);
    const [key] = every.places;
    expect(key?.failure.at).toBe('/propertyNames/maxLength');
    expect(key?.failure.span).toEqual([9, 13]);
});

test('a member another needs is a place of its own', () => {
    const needs = '{"dependentRequired": {"a": ["b", "c"]}}';
    expect(places(needs, '{"a": 1, "c": 1}')).toEqual([['/b', 'dependentRequired']]);
    expect(places(needs, '{"c": 1}')).toEqual([]);
    const schemas = '{"dependentSchemas": {"a": {"required": ["b"]}}}';
    expect(places(schemas, '{"a": 1}')).toEqual([['/b', 'required']]);
    expect(places(schemas, '{"c": 1}')).toEqual([]);
});

test("an object's members are walked keyword by keyword, in one order", () => {
    const schema = `{
        "required": ["r"],
        "dependentRequired": {"a": ["d"]},
        "properties": {"a": {"type": "string"}},
        "patternProperties": {"^x": {"type": "number"}},
        "additionalProperties": false,
        "dependentSchemas": {"a": {"required": ["s"]}}
    }`;
    expect(places(schema, '{"a": 1, "x1": "s", "z": 1}')).toEqual([
        ['/r', 'required'],
        ['/d', 'dependentRequired'],
        ['/a', 'type'],
        ['/x1', 'type'],
        ['/z', 'false'],
        ['/s', 'required'],
    ]);
    // Without the member another needs, neither what it needs nor its schema is asked.
    expect(places(schema, '{"r": 1}')).toEqual([['/r', 'false']]);
});

test('a reference and what applies in place are walked at the same pointer', () => {
    const schema = Schema.read(
        '{"$ref": "#/$defs/a", "$defs": {"a": {"properties": {"x": {"type": "string"}}}}}',
    );
    const every = schema.checkEvery('{"x": 1}', 16);
    expect(named(every)).toEqual([['/x', 'type']]);
    expect(every.places[0]?.failure.at).toBe('/$defs/a/properties/x/type');
    expect(
        places(
            '{"allOf": [{"properties": {"a": {"type": "string"}}}, {"required": ["b"]}]}',
            '{"a": 1}',
        ),
    ).toEqual([
        ['/a', 'type'],
        ['/b', 'required'],
    ]);
});

test('a value is walked by the branch its condition chooses', () => {
    const schema =
        '{"if": {"properties": {"kind": {"const": "a"}}}, ' +
        '"then": {"required": ["x"]}, "else": {"required": ["y"]}}';
    expect(places(schema, '{"kind": "a"}')).toEqual([['/x', 'required']]);
    expect(places(schema, '{"kind": "b"}')).toEqual([['/y', 'required']]);
    expect(places('{"if": {"const": 1}, "then": false}', '2')).toEqual([]);
});

test('a walk agrees with a check on whether a value holds', () => {
    const cases: [string, string][] = [
        [PERSON, '{"age": -1}'],
        [PERSON, '{"name": "Ada", "email": "a"}'],
        ['{"contains": {"type": "string"}}', '[1]'],
        ['{"contains": {"type": "string"}}', '["a"]'],
        ['{"not": {"type": "string"}}', '1'],
        ['{"propertyNames": false}', '{}'],
    ];
    for (const [written, value] of cases) {
        const schema = Schema.read(written);
        const first = schema.check(value) === undefined;
        expect(schema.checkEvery(value, 16).holds, value).toBe(first);
        expect(schema.checkEvery(value, 0).holds, value).toBe(first);
    }
});

test('a walk is held to the limits a check is', () => {
    const read = (limits: Limits): Schema => Schema.readAll('', [['', '{"items": {}}']], limits);
    expect(refusal(() => read(new Limits().work(2)).checkEvery('[1, 2]', 16)).kind).toBe(
        'too_much',
    );
    expect(read(new Limits().work(3)).checkEvery('[1, 2]', 16).holds).toBe(true);
    expect(refusal(() => read(new Limits().nesting(1)).checkEvery('[1]', 16)).kind).toBe(
        'too_deep',
    );
    expect(read(new Limits().nesting(2)).checkEvery('[1]', 16).holds).toBe(true);
    const unread = refusal(() => Schema.read('{}').checkEvery('[', 16));
    expect(unread.kind).toBe('end');
});
