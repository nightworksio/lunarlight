// A GitHub branch moved from the commit its caller names, as the Rust crate moves it: these hold
// each rule here, where the shared vectors hold the two to one answer.
import { describe, expect, test } from 'vitest';

import { type HttpResponse, exposedBody } from '@nightworksio/lunarlight-http';
import { Api, type MovingFrom } from '../src/index.ts';
import { driven } from '../../tools/flows.ts';
import { kindOf } from './thrown.ts';

const FROM = '1'.repeat(40);
const TO = '2'.repeat(40);
const ELSE = '3'.repeat(40);

/** The repository and the branch, as GitHub's GraphQL API answers them at `oid`. */
function at(oid: string): string {
    return `{"data": {"repository": {"id": "R_1", "ref": {"target": {"oid": "${oid}"}}}}}`;
}

const MOVED = '{"data": {"updateRefs": {"clientMutationId": null}}}';
const FAILED =
    '{"data": {"updateRefs": null}, "errors": [{"type": "UNPROCESSABLE", "path": ["updateRefs"],' +
    ' "message": "Reference update failed"}]}';

/** The move of the branch `state` of `a/b` from {@link FROM} to {@link TO}. */
function moving(): MovingFrom {
    return Api.github().repository('a/b').moveBranchFrom('state', FROM, TO);
}

/** How many requests the move sent for `answers`, and the commit it found or the kind it threw. */
function ran(answers: readonly (readonly [number, string])[]): [number, string] {
    const given: HttpResponse[] = answers.map(([status, body]) => ({ status, headers: [], body }));
    const { sent, came } = driven(moving(), given.values());
    if (came !== undefined && 'found' in came) {
        return [sent.length, came.found.commit()];
    }
    return [
        sent.length,
        kindOf(() => {
            throw came?.failed;
        }) ?? 'none',
    ];
}

/** A GraphQL request's variables, as it sent them. */
interface Variables {
    readonly ref?: string;
    readonly input?: {
        readonly repositoryId: string;
        readonly refUpdates: readonly unknown[];
    };
}

/** The variables a GraphQL request sent. */
function variables(body: unknown): Variables {
    return (JSON.parse(String(body)) as { variables: Variables }).variables;
}

describe('a branch moved from the commit named', () => {
    test('is moved from it alone', () => {
        const flow = moving();
        const read = flow.start();
        expect(read.url.expose()).toBe('https://api.github.com/graphql');
        expect(variables(exposedBody(read)).ref).toBe('refs/heads/state');
        const step = flow.answer({ status: 200, headers: [], body: at(FROM) });
        if (step.act !== 'send') {
            throw new Error('the branch is moved');
        }
        const { input } = variables(exposedBody(step.request));
        expect(input?.repositoryId).toBe('R_1');
        expect(input?.refUpdates[0]).toEqual({
            name: 'refs/heads/state',
            beforeOid: FROM,
            afterOid: TO,
            force: true,
        });
        expect(
            ran([
                [200, at(FROM)],
                [200, MOVED],
            ]),
        ).toEqual([2, TO]);
    });

    test('is left where it is elsewhere', () => {
        expect(ran([[200, at(ELSE)]])).toEqual([1, 'conflict']);
        const gone = '{"data": {"repository": {"id": "R_1", "ref": null}}}';
        expect(ran([[200, gone]])).toEqual([1, 'missing']);
        expect(ran([[200, '{"data": {"repository": null}}']])).toEqual([1, 'missing']);
    });

    test('is settled by where the branch is where the move is not said to be made', () => {
        expect(
            ran([
                [200, at(FROM)],
                [200, FAILED],
                [200, at(ELSE)],
            ]),
        ).toEqual([3, 'conflict']);
        expect(
            ran([
                [200, at(FROM)],
                [502, '{}'],
                [200, at(TO)],
            ]),
        ).toEqual([3, TO]);
        const [sent, stood] = ran([
            [200, at(FROM)],
            [502, '{}'],
            [200, at(FROM)],
        ]);
        expect(sent).toBe(3);
        expect(stood).not.toBe(TO);
    });

    test('is found by any HTTP client, as every flow is run', async () => {
        const answers: HttpResponse[] = [at(FROM), MOVED].map((body) => ({
            status: 200,
            headers: [],
            body,
        }));
        const found = await moving().run(() =>
            Promise.resolve(answers.shift() ?? { status: 500, headers: [], body: '' }),
        );
        expect(found.commit()).toBe(TO);
        expect(answers).toEqual([]);
    });

    test('starts again from its read', () => {
        const flow = moving();
        flow.start();
        flow.answer({ status: 200, headers: [], body: at(FROM) });
        flow.start();
        const step = flow.answer({ status: 200, headers: [], body: at(FROM) });
        expect(step.act).toBe('send');
    });

    test('is refused before it is sent where it cannot be moved', () => {
        const github = Api.github().repository('a/b');
        for (const [name, from, to] of [
            ['..', FROM, TO],
            ['state', 'abc', TO],
            ['state', FROM, 'abc'],
        ] as const) {
            expect(kindOf(() => github.moveBranchFrom(name, from, to))).toBe('bad_name');
        }
        for (const api of [Api.gitlab(), Api.codeberg()]) {
            const repository = api.repository('a/b');
            expect(kindOf(() => repository.moveBranchFrom('state', FROM, TO))).toBe('unsupported');
        }
    });
});
