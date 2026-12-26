import { describe, expect, test } from 'vitest';

import {
    Api,
    Change,
    type Committed,
    ForgeError,
    type HttpRequest,
    Revision,
} from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';

import { kindOf } from '../../forge/test/thrown.ts';
import { driven } from '../../tools/flows.ts';
import { commitFilesGraphed } from '../src/index.ts';

const repository = Api.github().repository('acme/app');

/** A change that makes `a`, replaces `b` at `r1` and removes `c` at `r2`. */
function three(message = 'm'): Change {
    return Change.new(message)
        .create('a', '1')
        .update('b', '2', new Revision('r1'))
        .delete('c', new Revision('r2'));
}

/** The head `h1` and what it holds at each of {@link three}'s paths, `f1` as `entry` says. */
function held(entry: unknown = { type: 'blob', mode: 33188, oid: 'r1' }): string {
    const f2 = { type: 'blob', mode: 33261, oid: 'r2' };
    const target = { oid: 'h1', f0: null, f1: entry, f2 };
    return JSON.stringify({ data: { repository: { ref: { target } } } });
}

/** A mutation's answer of the commit `c2`. */
const MADE = '{"data":{"createCommitOnBranch":{"commit":{"oid":"c2"}}}}';

/** The query and the variables `request` sends. */
function sent(request: HttpRequest): { query: string; variables: Record<string, unknown> } {
    return JSON.parse(exposedBody(request) as string) as {
        query: string;
        variables: Record<string, unknown>;
    };
}

/** What the flow of {@link three} sends and finds where the head answers `head` and then `then`. */
function ran(
    head: string,
    then = MADE,
    message = 'm',
): { sent: HttpRequest[]; found?: Committed; failed?: unknown } {
    const flow = commitFilesGraphed(repository, 'main', three(message));
    const answers = [head, then].map((body) => ({ status: 200, headers: [], body }));
    const { sent: asked, came } = driven(flow, answers[Symbol.iterator]());
    return { sent: asked, ...came };
}

/** The kind of what the flow of {@link three} fails with, and the path it names. */
function refused(head: string, then = MADE): [string, string | undefined] {
    const { failed } = ran(head, then);
    if (!(failed instanceof ForgeError)) {
        throw new Error('the flow was not refused');
    }
    return [failed.kind, failed.path];
}

describe('a change written in one GraphQL commit', () => {
    test('reads the head in a repeatable query and writes in a sealed mutation', () => {
        const { sent: asked, found } = ran(held(), MADE, 'Sync\n\nWhy');
        expect(found?.commit()).toBe('c2');
        const [read, write] = asked;
        if (read === undefined || write === undefined) {
            throw new Error('two requests are sent');
        }
        expect([read.method, read.repeatable, read.url.expose()]).toEqual([
            'POST',
            true,
            'https://api.github.com/graphql',
        ]);
        expect(sent(read).variables).toEqual({
            owner: 'acme',
            name: 'app',
            ref: 'refs/heads/main',
            p0: 'a',
            p1: 'b',
            p2: 'c',
        });
        expect(write.repeatable).toBeUndefined();
        // Sealed: neither a text nor bytes, so a printed request shows its length alone.
        expect(write.body).not.toBeTypeOf('string');
        expect(write.body).not.toBeInstanceOf(Uint8Array);
        expect(sent(write).variables).toEqual({
            input: {
                branch: { repositoryNameWithOwner: 'acme/app', branchName: 'main' },
                message: { headline: 'Sync', body: 'Why' },
                expectedHeadOid: 'h1',
                fileChanges: {
                    additions: [
                        { path: 'a', contents: 'MQ==' },
                        { path: 'b', contents: 'Mg==' },
                    ],
                    deletions: [{ path: 'c' }],
                },
            },
        });
    });

    test('is written with any client', async () => {
        const answers = [held(), MADE];
        const asked: HttpRequest[] = [];
        const made = await commitFilesGraphed(repository, 'main', three()).run((request) => {
            asked.push(request);
            const body = answers[asked.length - 1] ?? '';
            return Promise.resolve({ status: 200, headers: [], body });
        });
        expect(made.commit()).toBe('c2');
        expect(asked.map((request) => request.repeatable)).toEqual([true, undefined]);
    });

    test('writes a message as a headline and a body', () => {
        for (const [message, written] of [
            ['Sync', { headline: 'Sync' }],
            ['Sync\nWhy', { headline: 'Sync', body: 'Why' }],
            ['Sync\n\nWhy', { headline: 'Sync', body: 'Why' }],
            ['Sync\n\n\nWhy', { headline: 'Sync', body: '\nWhy' }],
            ['Sync\n', { headline: 'Sync', body: '' }],
        ] as const) {
            const write = ran(held(), MADE, message).sent[1];
            if (write === undefined) {
                throw new Error('the mutation is sent');
            }
            const { input } = sent(write).variables as { input: { message: unknown } };
            expect(input.message, JSON.stringify(message)).toEqual(written);
        }
    });

    test('is a conflict that names a file not as the change expects it', () => {
        const file = (type: string, mode: number, oid: string): unknown => ({ type, mode, oid });
        for (const entry of [
            null,
            file('blob', 33188, 'r9'),
            file('tree', 16384, 'r1'),
            file('blob', 40960, 'r1'),
            file('commit', 57344, 'r1'),
            'r1',
        ]) {
            expect(refused(held(entry)), JSON.stringify(entry)).toEqual(['conflict', 'b']);
        }
        const made = JSON.parse(held()) as { data: { repository: { ref: { target: object } } } };
        const target = { ...made.data.repository.ref.target, f0: file('blob', 33188, 'x') };
        const there = JSON.stringify({ data: { repository: { ref: { target } } } });
        expect(refused(there)).toEqual(['conflict', 'a']);
        const removed = held().replace('"f2":{"type":"blob","mode":33261,"oid":"r2"}', '"f2":null');
        expect(refused(removed)).toEqual(['conflict', 'c']);
        // A file with no mode, or one written otherwise, is no link.
        expect(ran(held({ type: 'blob', oid: 'r1' })).found?.commit()).toBe('c2');
        expect(ran(held({ type: 'blob', mode: '40960', oid: 'r1' })).found?.commit()).toBe('c2');
    });

    test('is missing where the repository or the branch is not there', () => {
        for (const head of [
            '{"data":{"repository":null},"errors":[{"type":"NOT_FOUND"}]}',
            '{"data":{"repository":{"ref":null}}}',
            '{"data":{"repository":{"ref":{"target":{}}}}}',
            '{"data":{"repository":{"ref":{"target":{"oid":7}}}}}',
        ]) {
            expect(refused(head), head).toEqual(['missing', undefined]);
        }
    });

    test('says why a mutation was refused', () => {
        const answer = (errors: unknown): string =>
            JSON.stringify({ data: { createCommitOnBranch: null }, errors });
        const stale = { type: 'STALE_DATA', message: 'Expected branch to point to h1' };
        expect(refused(held(), answer([stale]))).toEqual(['conflict', undefined]);
        expect(refused(held(), answer([{ type: 'FORBIDDEN' }, stale]))).toEqual([
            'conflict',
            undefined,
        ]);
        const { failed } = ran(
            held(),
            answer([
                { type: 'FORBIDDEN', message: 'Resource not accessible' },
                { message: 'and more' },
                { type: 'UNPROCESSABLE' },
            ]),
        );
        expect(failed).toBeInstanceOf(ForgeError);
        const declined = failed as ForgeError;
        expect([declined.kind, declined.status, declined.said]).toEqual([
            'declined',
            200,
            'Resource not accessible; and more',
        ]);
        expect(refused(held(), answer([{ type: 'NOT_FOUND' }]))[0]).toBe('missing');
        const besides = answer([{ message: 'and more' }, { type: 'NOT_FOUND' }]);
        expect(refused(held(), besides)[0]).toBe('missing');
        expect(refused(held(), '{"data":{"createCommitOnBranch":null}}')[0]).toBe('malformed');
        const unnamed = '{"data":{"createCommitOnBranch":{"commit":{"oid":7}}}}';
        expect(refused(held(), unnamed)[0]).toBe('malformed');
        expect(refused(held(), '{"data":null,"errors":[{"message":"no"}]}')[0]).toBe('declined');
    });

    test('reads the head again where it is started again', () => {
        const flow = commitFilesGraphed(repository, 'main', three());
        const read = flow.start();
        expect(flow.answer({ status: 200, headers: [], body: held() }).act).toBe('send');
        expect(sent(flow.start())).toEqual(sent(read));
        expect(flow.answer({ status: 200, headers: [], body: held() }).act).toBe('send');
    });

    test('refuses a change before anything is asked', () => {
        const change = three();
        expect(kindOf(() => commitFilesGraphed(repository, '', change))).toBe('bad_name');
        expect(kindOf(() => commitFilesGraphed(repository, 'main', Change.new('m')))).toBe('empty');
        const gitlab = Api.gitlab().repository('acme/app');
        expect(kindOf(() => commitFilesGraphed(gitlab, 'main', change))).toBe('unsupported');
        const forgejo = Api.codeberg().repository('acme/app');
        expect(kindOf(() => commitFilesGraphed(forgejo, 'main', change))).toBe('unsupported');
    });
});
