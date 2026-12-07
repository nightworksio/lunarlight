import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { failures } from '../../tools/vectors.ts';
import { answer } from './answer.ts';

const CHECK = {
    id: 'a',
    title: 'A',
    status: 'warn',
    what: 'what',
    means: 'means',
    todo: 'todo',
    location: null,
    evidence: [],
};

test('every vector is answered', async () => {
    const vectors = vectorsOf('doctor');
    expect(vectors.length).toBeGreaterThanOrEqual(15);
    expect(await failures(vectors, answer)).toEqual([]);
});

test('every vector of how a value is shown is answered', async () => {
    // The rule the text report writes by is a component of its own, and this package exports it.
    const vectors = vectorsOf('shown');
    expect(vectors.length).toBeGreaterThanOrEqual(11);
    expect(await failures(vectors, answer)).toEqual([]);
});

test('a vector that asks what no report holds is refused', () => {
    const report = (check: object) => () => answer({ name: 'doctor', checks: [check] });
    expect(report({ ...CHECK, status: 'error' })).toThrow('error is no status');
    expect(report({ ...CHECK, todo: null })).toThrow('undefined is no text');
    expect(report({ ...CHECK, to_do: 'todo' })).toThrow('does not know how to answer to_do');
    const location = { file: 'a', line: '3', column: null };
    expect(report({ ...CHECK, location })).toThrow('"3" is no count');
});

test('no answer holds a secret its vector handed over', () => {
    let handed = 0;
    for (const { input, expect: expected } of vectorsOf('doctor')) {
        const secrets = JSON.stringify(input).match(/"secret":"[^"]*"/g) ?? [];
        for (const secret of secrets.map((held) => held.slice('"secret":"'.length, -1))) {
            handed += 1;
            expect(JSON.stringify(expected)).not.toContain(secret);
            expect(JSON.stringify(answer(input))).not.toContain(secret);
        }
    }
    expect(handed).toBe(7);
});
