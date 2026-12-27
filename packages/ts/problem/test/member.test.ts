// A problem's extension members, held to what the Rust crate's own tests hold them to: each reason
// a member is refused by, in its order, and what a problem shows of one.
import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    MOST_MEMBERS,
    MOST_MEMBER_BYTES,
    MOST_MEMBER_DEPTH,
    MOST_MEMBER_NAME,
    MemberError,
    Problem,
    codes,
} from '../src/index.ts';
import { deepest } from '../src/member.ts';

const { ACME_E0001, LATE } = codes('https://acme.example/errors', {
    ACME_E0001: {
        status: 409,
        title: 'The order has already shipped',
        docs: 'Return it instead.',
    },
    LATE: { status: 504, title: 'Late', docs: 'Wait.', severity: 'critical', exit: 4 },
});

const aProblem = (): Problem => new Problem(ACME_E0001, 'Order 7 shipped.', 'm', 't');

/** The kind of the refusal of the member `name` of `value` by `problem`. */
function refused(problem: Problem, name: string, value: string): string {
    try {
        problem.withMember(name, value);
    } catch (error) {
        if (error instanceof MemberError) {
            return error.kind;
        }
        throw error;
    }
    return 'taken';
}

/** A problem with members of the names `names`, each of the value `1`. */
function of(names: readonly string[]): Problem {
    return names.reduce((problem, name) => problem.withMember(name, '1'), aProblem());
}

test("what a member is held to is the Rust crate's", () => {
    const held = tables('problem');
    expect(MOST_MEMBERS).toBe(held['MOST_MEMBERS']);
    expect(MOST_MEMBER_NAME).toBe(held['MOST_MEMBER_NAME']);
    expect(MOST_MEMBER_BYTES).toBe(held['MOST_MEMBER_BYTES']);
    expect(MOST_MEMBER_DEPTH).toBe(held['MOST_MEMBER_DEPTH']);
});

test('members are kept in the order they were given, without the whitespace around', () => {
    const problem = aProblem()
        .withMember('zebra', ' [1, 2]\n')
        .withMember('apple', '\t{"a" : 1}\r');
    expect(problem.members).toEqual([
        ['zebra', '[1, 2]'],
        ['apple', '{"a" : 1}'],
    ]);
    expect(aProblem().members).toEqual([]);
    expect(aProblem().withMember('a', '1').members).toEqual([['a', '1']]);
});

test('a member is written after the document’s own, as it was given', () => {
    const cause = new Problem(LATE, 'Late.', 'm', 't').withMember('opens', '"08:00"');
    const problem = aProblem()
        .withMember('errors', ' [{"pointer" : "/name"}, 1.0]\n')
        .withRetryAfter(2_000)
        .causedBy(cause)
        .withDetail('carrier answered 200')
        .withMember('cut', 'false');
    expect(problem.detail).toBe('carrier answered 200');
    expect(problem.document()).toBe(
        '{"type":"https://acme.example/errors#acme_e0001",' +
            '"title":"The order has already shipped","status":409,' +
            '"detail":"Order 7 shipped.","code":"ACME_E0001","means":"m","todo":"t",' +
            '"severity":"error","retry_after":2,"cause":{"type":"https://acme.example/errors#late",' +
            '"title":"Late","status":504,"detail":"Late.","code":"LATE","means":"m","todo":"t",' +
            '"severity":"critical","opens":"08:00"},' +
            '"errors":[{"pointer" : "/name"}, 1.0],"cut":false}',
    );
    expect(JSON.parse(JSON.stringify(problem))).toStrictEqual(JSON.parse(problem.document()));
    expect(Object.keys(problem.toJSON()).slice(-3)).toEqual(['cause', 'errors', 'cut']);
    expect(problem.toJSON()['errors']).toEqual([{ pointer: '/name' }, 1]);
    expect(aProblem().document()).toBe(JSON.stringify(aProblem()));
});

test('a name is a letter and then letters, digits and underscores', () => {
    for (const name of ['a', 'Z', 'errors', 'field_errors_2', 'a_', 'n'.repeat(64)]) {
        expect(refused(aProblem(), name, '1'), name).toBe('taken');
    }
    const names = ['', '1st', '_a', 'a-b', 'a b', 'a.b', 'érrors', 'errörs', 'a\u0000', 'a\n'];
    for (const name of [...names, 'n'.repeat(65)]) {
        expect(refused(aProblem(), name, '1'), name).toBe('name');
    }
});

test('a name the document writes itself is reserved', () => {
    const reserved = [
        'type',
        'title',
        'status',
        'detail',
        'instance',
        'code',
        'means',
        'todo',
        'severity',
        'retry_after',
        'cause',
        'message',
        'state',
        'remedies',
        'steps',
        'detail_withheld',
    ];
    for (const name of reserved) {
        expect(refused(aProblem(), name, '1'), name).toBe('reserved');
    }
    expect(refused(aProblem(), 'Type', '1')).toBe('taken');
    expect(refused(aProblem(), 'types', '1')).toBe('taken');
});

test('a name is given once, and a problem holds so many', () => {
    expect(refused(of(['a', 'b']), 'a', '2')).toBe('repeated');
    expect(refused(of(['a', 'b']), 'b', '1')).toBe('repeated');
    const names = Array.from({ length: MOST_MEMBERS }, (_, at) => `m${String(at)}`);
    expect(of(names).members).toHaveLength(16);
    expect(refused(of(names), 'one_more', '1')).toBe('too_many');
    expect(refused(of(names), 'm3', '1')).toBe('repeated');
});

test('a value is bounded in bytes once the whitespace around it is gone', () => {
    const at = `"${'a'.repeat(MOST_MEMBER_BYTES - 2)}"`;
    expect(refused(aProblem(), 'text', at)).toBe('taken');
    expect(refused(aProblem(), 'text', `  ${at}\n`)).toBe('taken');
    expect(refused(aProblem(), 'text', `"${'a'.repeat(MOST_MEMBER_BYTES - 1)}"`)).toBe('too_long');
    expect(refused(aProblem(), 'text', '['.repeat(MOST_MEMBER_BYTES + 1))).toBe('too_long');
    const wide = `"${'é'.repeat(MOST_MEMBER_BYTES / 2 - 1)}"`;
    expect(refused(aProblem(), 'text', wide)).toBe('taken');
    expect(refused(aProblem(), 'text', `"${'é'.repeat(MOST_MEMBER_BYTES / 2)}"`)).toBe('too_long');
});

test('a value nests no deeper than it may', () => {
    const nested = (depth: number): string => '['.repeat(depth) + ']'.repeat(depth);
    expect(refused(aProblem(), 'nested', nested(32))).toBe('taken');
    expect(refused(aProblem(), 'nested', nested(33))).toBe('too_deep');
    expect(refused(aProblem(), 'nested', '{'.repeat(33))).toBe('too_deep');
});

test('depth counts arrays and objects outside strings', () => {
    expect(deepest('1')).toBe(0);
    expect(deepest('[]')).toBe(1);
    expect(deepest('{"a":[{}]}')).toBe(3);
    expect(deepest('[[1],[[2]],[3]]')).toBe(3);
    expect(deepest('"[[[{{{"')).toBe(0);
    expect(deepest('["a\\"[[","b\\\\",[1]]')).toBe(2);
    expect(deepest('["\\\\\\"[["]')).toBe(1);
    expect(deepest(']]][[')).toBe(2);
    expect(deepest('}[{')).toBe(2);
    expect(deepest('{}{}')).toBe(1);
    expect(deepest('[][[]]')).toBe(2);
});

test('a value is one JSON value', () => {
    for (const value of ['1', '-1.5e3', '"a"', 'null', 'true', '[]', '{}', '{"a":1,"a":2}']) {
        expect(refused(aProblem(), 'value', value), value).toBe('taken');
    }
    const none = ['', ' \n', '{', '1 2', "'a'", '{"a":}', '[1,]', 'nul', '01', '"a\tb"', '{1:2}'];
    for (const value of [...none, 'NaN']) {
        expect(refused(aProblem(), 'value', value), value).toBe('json');
    }
});

test('a member is refused by the first reason that holds', () => {
    expect(refused(aProblem(), '1st', '{')).toBe('name');
    expect(refused(aProblem(), 'type', '{')).toBe('reserved');
    expect(refused(of(['a']), 'a', '{')).toBe('repeated');
    expect(refused(aProblem(), 'a', '['.repeat(MOST_MEMBER_BYTES + 1))).toBe('too_long');
    expect(refused(aProblem(), 'a', '['.repeat(33))).toBe('too_deep');
});

test('a problem shows none of a member, and its refusal says its reason', () => {
    const problem = aProblem().withMember('token', '"hunter2"');
    expect(inspect(problem)).not.toContain('hunter2');
    expect(inspect(problem)).not.toContain('token');
    expect(problem.toString()).toBe('ACME_E0001: Order 7 shipped.');
    expect(Object.keys(problem)).not.toContain('members');
    expect(problem.document().endsWith(',"token":"hunter2"}')).toBe(true);
    const error = new MemberError('json');
    expect(error.name).toBe('MemberError');
    expect(error.message).toBe('the value of an extension member is not one JSON value');
    const kinds = ['name', 'reserved', 'repeated', 'too_many', 'too_long', 'too_deep'] as const;
    const said = new Set([error.message, ...kinds.map((kind) => new MemberError(kind).message)]);
    expect(said.size).toBe(7);
    for (const sentence of said) {
        expect(sentence).toContain('extension member');
    }
});
