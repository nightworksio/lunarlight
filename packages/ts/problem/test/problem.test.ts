import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { type Explain, PROBLEM, Problem, codes, respond } from '../src/index.ts';

const { ACME_E0001 } = codes('https://acme.example/errors', {
    ACME_E0001: {
        status: 409,
        title: 'The order has already shipped',
        docs: 'Return it instead.',
    },
});

const aProblem = () =>
    new Problem(
        ACME_E0001,
        'Order 7 shipped this morning.',
        'It can no longer be changed.',
        'Return it when it arrives.',
    );

test('a problem carries its code and its three explanations', () => {
    const problem = aProblem();
    expect(problem.code).toBe(ACME_E0001);
    expect([problem.what, problem.means, problem.todo]).toEqual([
        'Order 7 shipped this morning.',
        'It can no longer be changed.',
        'Return it when it arrives.',
    ]);
    expect(problem.detail).toBeUndefined();
    expect(problem.status).toBe(409);
    expect(problem.toString()).toBe('ACME_E0001: Order 7 shipped this morning.');
    expect(problem).toBeInstanceOf(Error);
    expect(problem.name).toBe('Problem');
});

test('a problem is written as a problem document, without its detail', () => {
    const problem = aProblem().withDetail('carrier answered 200');
    expect(problem.detail).toBe('carrier answered 200');
    expect(JSON.parse(JSON.stringify(problem))).toStrictEqual({
        type: 'https://acme.example/errors#acme_e0001',
        title: 'The order has already shipped',
        status: 409,
        detail: 'Order 7 shipped this morning.',
        code: 'ACME_E0001',
        means: 'It can no longer be changed.',
        todo: 'Return it when it arrives.',
    });
});

test('a credential in a service message never reaches the problem', () => {
    const value = ['abc', '123'].join('');
    const problem = aProblem().withDetail(
        `could not apply:\n  ACME_API_KEY: ${value}\n  retries: 3`,
    );
    expect(problem.detail).toBe('could not apply:\n  ACME_API_KEY: [REDACTED]\n  retries: 3');
    expect(inspect(problem, { showHidden: true, depth: 9 })).not.toContain(value);
    expect(new Problem(ACME_E0001, 'a', 'b', 'c', `TOKEN=${value}`).detail).toBe(
        'TOKEN= [REDACTED]',
    );
});

test('detail that carries no credential is untouched', () => {
    const said = 'connection refused (os error 61)';
    expect(aProblem().withDetail(said).detail).toBe(said);
});

test('a request is answered with the problem, its status and its media type', async () => {
    const answer = respond(aProblem(), { 'content-type': 'text/plain', 'retry-after': '5' });
    expect(answer.status).toBe(409);
    expect(answer.headers.get('content-type')).toBe(PROBLEM);
    expect(answer.headers.get('retry-after')).toBe('5');
    expect(await answer.json()).toMatchObject({ code: 'ACME_E0001', status: 409 });
    expect(respond(aProblem()).headers.get('content-type')).toBe('application/problem+json');
});

test('a typed error becomes a problem under the code it is given', () => {
    const shipped: Explain = { explain: (code) => new Problem(code, 'what', 'means', 'todo') };
    const problem = shipped.explain(ACME_E0001);
    expect(problem.code).toBe(ACME_E0001);
    expect(problem.what).toBe('what');
});
