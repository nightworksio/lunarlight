import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import { Api, type Committed, ForgeError, type HttpRequest } from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';

import { kindOf } from '../../forge/test/thrown.ts';
import { answeredJson as response, driven } from '../../tools/flows.ts';
import { Files, MOST_TREE_ENTRIES, commitAt, foundBranch, replaceTree } from '../src/index.ts';

const repository = Api.github().repository('acme/app');
const H1 = '1'.repeat(40);
const C2 = '2'.repeat(40);
const C3 = '3'.repeat(40);

/** The answer to the read of the repository, its branch at `oid`. */
function at(oid: string): unknown {
    return { data: { repository: { id: 'R_1', ref: { target: { oid } } } } };
}

/** The body `request` sends, as JSON. */
function sent(request: HttpRequest | undefined): Record<string, unknown> {
    if (request === undefined) {
        throw new Error('the request is sent');
    }
    return JSON.parse(exposedBody(request) as string) as Record<string, unknown>;
}

/** The kind and the words of what a flow failed with. */
function refused(failed: unknown): [string, string | undefined] {
    if (!(failed instanceof ForgeError)) {
        throw new Error('the flow was not refused');
    }
    return [failed.kind, failed.answered];
}

describe('files a commit is to leave', () => {
    test('name themselves and show none of what they hold', () => {
        const files = Files.new('m').hold('a', 's3cret').remove('b');
        expect([files.message(), files.len(), files.isEmpty()]).toEqual(['m', 2, false]);
        expect(Files.new('m').isEmpty()).toBe(true);
        expect(JSON.stringify(files)).toBe(
            '{"message":"m","files":["hold a, 6 bytes","remove b"]}',
        );
        expect(inspect(files)).not.toContain('s3cret');
    });

    test('are bytes of their own', () => {
        const bytes = new Uint8Array([49]);
        const files = Files.new('m').hold('a', bytes);
        bytes[0] = 50;
        const { variables } = sent(commitAt(repository, 'main', files, H1).start());
        expect(JSON.stringify(variables)).toContain('"contents":"MQ=="');
    });
});

describe('files written at a head', () => {
    const files = Files.new('Sync\n\nWhy').hold('a', '1').remove('b');

    test('go in one sealed mutation from that head', async () => {
        const flow = commitAt(repository, 'main', files, H1);
        const request = flow.start();
        expect(request.url.expose()).toBe('https://api.github.com/graphql');
        expect(request.repeatable).toBe(false);
        expect(request.body).not.toBeTypeOf('string');
        expect(sent(request)['variables']).toEqual({
            input: {
                branch: { repositoryNameWithOwner: 'acme/app', branchName: 'main' },
                message: { headline: 'Sync', body: 'Why' },
                expectedHeadOid: H1,
                fileChanges: {
                    additions: [{ path: 'a', contents: 'MQ==' }],
                    deletions: [{ path: 'b' }],
                },
            },
        });
        const made = { data: { createCommitOnBranch: { commit: { oid: C2 } } } };
        const committed = await flow.run(() => Promise.resolve(response(made)));
        expect(committed.commit()).toBe(C2);
    });

    test.each([
        ['STALE_DATA', 'conflict'],
        ['NOT_FOUND', 'missing'],
        ['FORBIDDEN', 'declined'],
    ])('refused as %s are a %s', (type, kind) => {
        const flow = commitAt(repository, 'main', files, H1);
        const body = { data: { createCommitOnBranch: null }, errors: [{ type }] };
        expect(kindOf(() => flow.answer(response(body)))).toBe(kind);
    });
});

/** What a tree of one file comes to where the move is answered `move`, and then `read`. */
function moved(
    move: ReturnType<typeof response>,
    ...read: ReturnType<typeof response>[]
): { asked: number; found?: Committed; failed?: unknown } {
    const flow = replaceTree(repository, 'main', Files.new('m').hold('a', '1'), H1);
    // The branch may be read at another commit than the one it is at.
    const made = [at(C3), { sha: 't1' }, { sha: C2 }].map((body) => response(body));
    const answers = [...made, move, ...read];
    const { sent: requests, came } = driven(flow, answers[Symbol.iterator]());
    return { asked: requests.length, ...came };
}

describe('a tree replaced', () => {
    const REFUSAL = { data: { updateRefs: null }, errors: [{ message: 'no such move' }] };

    test('is the files alone, the branch moved from the head named', async () => {
        const files = Files.new('Sync\n\nWhy')
            .hold('a', 'one\n')
            .hold('b', new Uint8Array([0xff, 0]))
            .remove('gone')
            .hold('c', '\u{feff}é')
            .hold('d', 'a\0b')
            .hold('e', '');
        const answers = [
            at(H1),
            { sha: 'b1' },
            { sha: 'd1' },
            { sha: 't1' },
            { sha: C2 },
            { data: { updateRefs: { clientMutationId: null } } },
        ];
        const asked: HttpRequest[] = [];
        const made = await replaceTree(repository, 'feature/x', files, H1).run((request) => {
            asked.push(request);
            return Promise.resolve(response(answers[asked.length - 1]));
        });
        expect(made.commit()).toBe(C2);
        const below = 'https://api.github.com/repos/acme/app/git';
        expect(asked.map((request) => request.url.expose())).toEqual([
            'https://api.github.com/graphql',
            `${below}/blobs`,
            `${below}/blobs`,
            `${below}/trees`,
            `${below}/commits`,
            'https://api.github.com/graphql',
        ]);
        expect(asked.map((request) => typeof request.body === 'string')).toEqual([
            true,
            false,
            false,
            false,
            true,
            true,
        ]);
        expect(asked.map((request) => request.repeatable)).toEqual([
            true,
            false,
            false,
            false,
            false,
            false,
        ]);
        expect(sent(asked[0])['variables']).toEqual({
            owner: 'acme',
            name: 'app',
            ref: 'refs/heads/feature/x',
        });
        expect(sent(asked[1])).toEqual({ content: '/wA=', encoding: 'base64' });
        const file = { mode: '100644', type: 'blob' };
        expect(sent(asked[3])).toEqual({
            tree: [
                { path: 'a', ...file, content: 'one\n' },
                { path: 'b', ...file, sha: 'b1' },
                { path: 'c', ...file, content: '\u{feff}é' },
                { path: 'd', ...file, sha: 'd1' },
                { path: 'e', ...file, content: '' },
            ],
        });
        expect(sent(asked[4])).toEqual({ message: 'Sync\n\nWhy', tree: 't1', parents: [H1] });
        const move = { name: 'refs/heads/feature/x', beforeOid: H1, afterOid: C2, force: false };
        expect(sent(asked[5])['variables']).toEqual({
            input: { repositoryId: 'R_1', refUpdates: [move] },
        });
    });

    test.each([
        ['on another commit', at(C3), 'conflict', undefined],
        ['at the head', at(H1), 'declined', 'no such move'],
        ['gone', { data: { repository: { id: 'R_1', ref: null } } }, 'missing', undefined],
        [
            'not shown',
            { data: { repository: null }, errors: [{ type: 'FORBIDDEN' }] },
            'declined',
            'no such move',
        ],
        ['not read', { errors: [{ type: 'RATE_LIMITED' }] }, 'declined', 'no such move'],
    ])('is refused by where the branch is: %s', (_, read, kind, said) => {
        const { asked, failed } = moved(response(REFUSAL), response(read));
        expect(asked).toBe(5);
        expect(refused(failed)).toEqual([kind, said]);
    });

    test('is made where the branch is at the commit, as a move sent twice finds it', () => {
        expect(moved(response(REFUSAL), response(at(C2))).found?.commit()).toBe(C2);
    });

    // An answer that is no refusal may come after the branch moved: each is followed by the read, and
    // stands only where that finds the head, or finds nothing.
    test.each([
        ['a gateway that failed', response({ message: 'Bad Gateway' }, 502), 'answered'],
        ['a token refused', response({ message: 'no' }, 403), 'forbidden'],
        ['a limit', response({ errors: [{ type: 'RATE_LIMITED' }] }), 'rate_limited'],
        ['no payload', response({ data: { updateRefs: null } }), 'malformed'],
        ['a payload that is none', response({ data: { updateRefs: [] } }), 'malformed'],
        ['no data', response({ data: null }), 'malformed'],
        ['a bare refusal', response({ errors: [{ message: 'no' }] }), 'declined'],
    ])('answered by %s is told by where the branch is', (_, move, kind) => {
        const kindAt = (read: ReturnType<typeof response>): string => {
            const { asked, failed } = moved(move, read);
            expect(asked).toBe(5);
            return refused(failed)[0];
        };
        expect(moved(move, response(at(C2))).found?.commit()).toBe(C2);
        expect(kindAt(response(at(C3)))).toBe('conflict');
        expect(kindAt(response(at(H1)))).toBe(kind);
        expect(kindAt(response({ message: 'down' }, 401))).toBe(kind);
    });

    test('said to be made is not read for', () => {
        const { asked, found } = moved(
            response({ data: { updateRefs: { clientMutationId: null } } }),
        );
        expect([asked, found?.commit()]).toEqual([4, C2]);
    });

    test('is missing where the repository is not there', () => {
        const flow = replaceTree(repository, 'main', Files.new('m').hold('a', '1'), H1);
        const gone = {
            data: { repository: null },
            errors: [{ type: 'NOT_FOUND', path: ['repository'] }],
        };
        expect(kindOf(() => flow.answer(response(gone)))).toBe('missing');
        flow.start();
        expect(flow.answer(response(at(H1))).act).toBe('send');
        expect(kindOf(() => flow.answer(response({ message: 'no' }, 422)))).toBe('answered');
    });

    test('is made of trees each on the one before, past what one request takes', () => {
        let files = Files.new('m');
        for (let at = 0; at <= MOST_TREE_ENTRIES; at += 1) {
            files = files.hold(`p/${String(at)}`, 'x');
        }
        const answers = [at(H1), { sha: 't1' }, { sha: 't2' }, { sha: C2 }].map((body) =>
            response(body),
        );
        const flow = replaceTree(repository, 'main', files, H1);
        const { sent: requests, came } = driven(flow, answers[Symbol.iterator]());
        const below = 'https://api.github.com/repos/acme/app/git';
        expect(requests.map((request) => request.url.expose())).toEqual([
            'https://api.github.com/graphql',
            `${below}/trees`,
            `${below}/trees`,
            `${below}/commits`,
            'https://api.github.com/graphql',
        ]);
        const first = sent(requests[1]);
        expect(first['base_tree']).toBeUndefined();
        expect(first['tree']).toHaveLength(MOST_TREE_ENTRIES);
        expect(sent(requests[2])).toEqual({
            base_tree: 't1',
            tree: [
                {
                    path: `p/${String(MOST_TREE_ENTRIES)}`,
                    mode: '100644',
                    type: 'blob',
                    content: 'x',
                },
            ],
        });
        expect(sent(requests[3])).toEqual({ message: 'm', tree: 't2', parents: [H1] });
        expect(came).toBeUndefined();
    });

    test('begins again where it is started again', () => {
        const files = Files.new('m')
            .hold('a', '1')
            .hold('b', new Uint8Array([0xff]));
        const flow = replaceTree(repository, 'main', files, H1);
        const read = flow.start();
        flow.answer(response(at(H1)));
        flow.answer(response({ sha: 'b1' }));
        expect(sent(flow.start())).toEqual(sent(read));
        flow.answer(response(at(H1)));
        const step = flow.answer(response({ sha: 'b1' }));
        const { tree } = sent(step.act === 'send' ? step.request : undefined);
        expect(tree).toHaveLength(2);
    });
});

test('files are refused before anything is asked', () => {
    const files = Files.new('m').hold('a', '1');
    const kinds = (branch: string, held: Files, head = H1, of = repository) =>
        [commitAt, replaceTree].map((write) => kindOf(() => write(of, branch, held, head)));
    expect(kinds('', files)).toEqual(['bad_name', 'bad_name']);
    for (const head of ['', 'main', '1111111', 'A'.repeat(40)]) {
        expect(kinds('main', files, head)).toEqual(['bad_name', 'bad_name']);
    }
    expect(kinds('main', Files.new('m'))).toEqual(['empty', 'empty']);
    expect(kinds('main', Files.new(' ').hold('a', '1'))).toEqual(['empty', 'empty']);
    expect(kinds('main', files.remove('a'))).toEqual(['too_many', 'too_many']);
    expect(kinds('main', files.hold('../b', '1'))).toEqual(['bad_path', 'bad_path']);
    // A tree of no file is none GitHub makes, though a commit may remove one.
    const gone = Files.new('m').remove('a');
    expect(commitAt(repository, 'main', gone, H1)).toBeDefined();
    expect(kindOf(() => replaceTree(repository, 'main', gone, H1))).toBe('empty');
    for (const api of [Api.gitlab(), Api.codeberg()]) {
        const other = api.repository('acme/app');
        expect(kinds('main', files, H1, other)).toEqual(['unsupported', 'unsupported']);
    }
});

test('a branch made of files is made last, once its commit is whole', async () => {
    const asked: string[] = [];
    const made = await foundBranch(repository, 'state', Files.new('m').hold('a', '1')).run(
        (request) => {
            asked.push(request.url.expose().split('/git/')[1] ?? '');
            return Promise.resolve({ ...response({ sha: C2, object: { sha: C2 } }), status: 201 });
        },
    );
    expect(made.commit()).toBe(C2);
    expect(asked).toEqual(['trees', 'commits', 'refs']);
});
