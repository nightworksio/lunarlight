// How a union whose options have keys, and what an object takes beside its fields, are compared: each
// side of a change a union or none, and each side of it open, closed or secret.
import { expect, test } from 'vitest';

import { type Change, Limits, Schema, compare } from '../src/index.ts';

/** What changes from `before` to `after`, each as where it is and how it changed. */
function changed(before: object, after: object): [string, string][] {
    const read = (schema: object) =>
        Schema.readAll('', [['', JSON.stringify(schema)]], new Limits(), 'x-secret').model();
    return compare(read(before), read(after)).map(({ at, what }: Change) => [at, what]);
}

const option = (key: string, type: object = {}, more: object = {}): object => ({
    type: 'object',
    properties: { [key]: type, ...more },
    required: [key],
});
const union = (...oneOf: object[]): object => ({ oneOf });
const STRING = { type: 'string' };

test('a union that keeps one option loses the others, and one option that joins a union adds them', () => {
    const named = (shape: object): object => ({ $defs: { Put: shape } });
    const [two, one] = [union(option('a'), option('b')), option('a')];
    expect(changed(named(two), named(one))).toEqual([['Put|b', 'removed']]);
    expect(changed(named(one), named(two))).toEqual([['Put|b', 'added']]);
    expect(changed(two, one)).toEqual([['#|b', 'removed']]);
});

test('an option is compared by its fields, whichever side writes it as a type of its own', () => {
    const named = (shape: object): object => ({ $defs: { Put: shape } });
    const [before, after] = [option('a', STRING), option('a', { type: 'integer' })];
    expect(changed(named(union(before, option('b'))), named(after))).toEqual([
        ['Put|a.a', 'retyped'],
        ['Put|b', 'removed'],
    ]);
    expect(changed(named(before), named(union(after, option('b'))))).toEqual([
        ['Put|a.a', 'retyped'],
        ['Put|b', 'added'],
    ]);
});

test('a closed set is a union of its strings against one, and no other type is', () => {
    const set = { enum: ['x', 'y'] };
    const field = (type: object): object => ({
        ...option('f', type),
        $defs: { Held: option('a'), Words: set },
    });
    const keyed = union({ enum: ['x'] }, option('a'));
    expect(changed(field(keyed), field(set))).toEqual([
        ['#.f|a', 'removed'],
        ['#.f = "y"', 'value_added'],
    ]);
    expect(changed(field(set), field(keyed))).toEqual([
        ['#.f = "y"', 'value_removed'],
        ['#.f|a', 'added'],
    ]);
    for (const other of [{ $ref: '#/$defs/Held' }, { $ref: '#/$defs/Words' }, STRING]) {
        expect(changed(field(keyed), field(other))).toEqual([['#.f', 'retyped']]);
        expect(changed(field(other), field(keyed))).toEqual([['#.f', 'retyped']]);
    }
});

test('a closed set that holds more than strings has no key, and its union is compared by place', () => {
    for (const values of [['x', 1], [1], [1, 2]]) {
        const before = union({ enum: values }, option('a'));
        const after = union({ enum: values }, option('b'));
        expect(changed(before, after)).toEqual([
            ['#|1.a', 'removed'],
            ['#|1.b', 'added'],
        ]);
    }
});

test('members of any value a secret keeps are those an open object takes, and no others', () => {
    const rest = (additionalProperties: unknown): object => ({
        type: 'object',
        properties: { a: {} },
        additionalProperties,
    });
    const secret = rest({ 'x-secret': true });
    expect([changed(rest(true), secret), changed(secret, rest(true))]).toEqual([[], []]);
    expect(changed(rest(false), secret)).toEqual([['#', 'opened']]);
    expect(changed(secret, rest(false))).toEqual([['#', 'closed']]);
    expect(changed(rest(STRING), secret)).toEqual([['#{}', 'retyped']]);
    expect(changed(secret, rest(STRING))).toEqual([['#{}', 'retyped']]);
    // Members a schema describes are typed, though it holds them to nothing.
    const described = rest({ description: 'Anything.' });
    expect(changed(rest(true), described)).toEqual([['#', 'narrowed']]);
    expect(changed(described, rest(true))).toEqual([['#', 'widened']]);
});
