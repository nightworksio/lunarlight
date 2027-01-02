// A tree whose absence is confirmed on Forgejo, by the directories above it and by the commit.
import { Api, type HttpResponse, Limits, type Repository } from '@nightworksio/lunarlight-forge';
import { describe, expect, test } from 'vitest';

import { refused } from '../../forge/test/thrown.ts';
import { driven } from '../../tools/flows.ts';
import { type Confirming, confirmedDirectory, confirmedTree } from '../src/index.ts';

const AT = 'https://codeberg.org/api/v1/repos/a/b';
const TREES = `${AT}/git/trees/main`;
const COMMIT = `${AT}/git/commits/main`;

/** A response of `status` and `body`. */
function response(status: number, body = '{}'): HttpResponse {
    return { status, headers: [], body };
}

const UNREAD = response(400, '{"message":"sha not found"}');

/** The repository `a/b` on Forgejo. */
function forgejo(): Repository {
    return Api.codeberg().repository('a/b');
}

/** A tree that lists `paths`, each of git's `kind`. */
function tree(kind: string, ...paths: string[]): HttpResponse {
    const listed = paths.map((path) => ({ path, mode: '040000', type: kind, sha: '1' }));
    return response(200, JSON.stringify({ sha: 't', truncated: false, tree: listed }));
}

/**
 * A page of a tree of two entries, which lists `path` alone, of git's `kind`: Forgejo says it is
 * `truncated` and counts both.
 */
function longer(kind: string, path: string): HttpResponse {
    const listed = [{ path, mode: '040000', type: kind, sha: '1' }];
    return response(
        200,
        JSON.stringify({ sha: 't', truncated: true, total_count: 2, tree: listed }),
    );
}

const NONE = tree('tree');

/** The URLs `flow` asks for, each answered by the next of `answers`, and what came of it. */
function asked(flow: Confirming, ...answers: HttpResponse[]): [string[], unknown] {
    const { sent, came } = driven(flow, answers.values());
    if (came === undefined) {
        throw new Error('the flow asked for more than it was answered');
    }
    const what =
        'failed' in came ? came.failed : (came.found?.items().map((one) => one.path()) ?? 'none');
    return [sent.map((request) => request.url.expose()), what];
}

describe('a tree whose absence is confirmed', () => {
    test('is asked for alone where a forge reads it or says it is not there', () => {
        const absent: [Api, number][] = [
            [Api.github(), 404],
            [Api.github(), 422],
            [Api.gitlab(), 404],
            [Api.codeberg(), 404],
        ];
        for (const [api, status] of absent) {
            const flow = confirmedDirectory(api.repository('a/b'), 'main', 'd');
            const [sent, found] = asked(flow, response(status));
            expect(found).toBe('none');
            expect(sent).toHaveLength(1);
        }
        for (const api of [Api.github(), Api.gitlab()]) {
            const [sent, failed] = asked(confirmedTree(api.repository('a/b'), 'main', 'd'), UNREAD);
            expect(failed).toMatchObject({ kind: 'answered', status: 400 });
            expect(sent).toHaveLength(1);
        }
        expect(asked(confirmedTree(forgejo(), 'main', 'd'), tree('tree', 'x'))).toEqual([
            [`${TREES}:d?recursive=true&per_page=50`],
            ['d/x'],
        ]);
        expect(asked(confirmedDirectory(forgejo(), 'main', 'd'), NONE)).toEqual([
            [`${TREES}:d?per_page=50`],
            [],
        ]);
    });

    test('is nothing where the directory above names no directory there', () => {
        for (const above of [tree('tree', 'c'), tree('blob', 'b'), tree('commit', 'b')]) {
            const flow = confirmedTree(forgejo(), 'main', 'a/b');
            expect(asked(flow, UNREAD, above)).toEqual([
                [`${TREES}:a/b?recursive=true&per_page=50`, `${TREES}:a?per_page=50`],
                'none',
            ]);
        }
        const further = confirmedTree(forgejo(), 'main', 'a/b');
        const [sent, found] = asked(further, UNREAD, UNREAD, tree('tree', 'b'));
        expect(found).toBe('none');
        expect(sent[2]).toBe(`${TREES}?per_page=50`);
        const deep = confirmedTree(forgejo(), 'main', 'a/b/c');
        expect(asked(deep, UNREAD, UNREAD, tree('tree', 'x'))).toEqual([
            [
                `${TREES}:a/b/c?recursive=true&per_page=50`,
                `${TREES}:a/b?per_page=50`,
                `${TREES}:a?per_page=50`,
            ],
            'none',
        ]);
        const gone = confirmedTree(forgejo(), 'main', 'a/b');
        expect(asked(gone, UNREAD, response(404))[1]).toBe('none');
    });

    test('is refused, as it was first, where a directory above names it', () => {
        const first = { kind: 'answered', status: 400, answered: 'sha not found' };
        const other = response(400, '{"message":"another refusal"}');
        const answers = [
            [UNREAD, tree('tree', 'b')],
            // On a later page of the directory above, and by the one above that.
            [UNREAD, longer('tree', 'c'), longer('tree', 'b')],
            [UNREAD, other, tree('tree', 'a')],
        ];
        for (const given of answers) {
            const [sent, failed] = asked(confirmedTree(forgejo(), 'main', 'a/b'), ...given);
            expect(failed).toMatchObject(first);
            expect(sent).toHaveLength(given.length);
        }
    });

    test('is not confirmed by a directory longer than is read', () => {
        const repository = Api.codeberg().limits(new Limits().items(1)).repository('a/b');
        const flow = (): Confirming => confirmedDirectory(repository, 'main', 'd');
        expect(asked(flow(), UNREAD, longer('tree', 'c'))[1]).toMatchObject({ status: 400 });
        // What it names is said, whatever follows it.
        expect(asked(flow(), UNREAD, longer('blob', 'd'))[1]).toBe('none');
    });

    test('is nothing at a root that is not read only where the commit is not there', () => {
        const root = (): Confirming => confirmedTree(forgejo(), 'main');
        expect(asked(root(), UNREAD, response(404))).toEqual([
            [`${TREES}?recursive=true&per_page=50`, COMMIT],
            'none',
        ]);
        expect(asked(root(), UNREAD, response(200))[1]).toMatchObject({ status: 400 });
        expect(asked(root(), UNREAD, response(503))[1]).toMatchObject({ status: 503 });
        const below = confirmedTree(forgejo(), 'main', 'a');
        const [sent, found] = asked(below, UNREAD, UNREAD, response(404));
        expect(found).toBe('none');
        expect(sent[2]).toBe(COMMIT);
    });

    test('is refused as a directory above it is', () => {
        const flow = confirmedTree(forgejo(), 'main', 'a/b');
        expect(asked(flow, UNREAD, response(503))[1]).toMatchObject({ status: 503 });
        expect(refused(() => confirmedTree(forgejo(), '')).kind).toBe('bad_name');
        expect(refused(() => confirmedDirectory(forgejo(), 'main', '/d')).kind).toBe('bad_path');
    });

    test('is asked for first where the flow is started again', () => {
        const flow = confirmedDirectory(forgejo(), 'main', 'd');
        flow.start();
        expect(flow.answer(UNREAD).act).toBe('send');
        expect(flow.start().url.expose()).toBe(`${TREES}:d?per_page=50`);
        const step = flow.answer(NONE);
        expect(step.act === 'done' ? step.found?.items() : undefined).toEqual([]);
    });

    test('is found with any client', async () => {
        const answers = [UNREAD, response(404)];
        const found = await confirmedTree(forgejo(), 'main', 'a').run(() =>
            Promise.resolve(answers.shift() ?? response(500)),
        );
        expect(found).toBeUndefined();
        expect(answers).toEqual([]);
    });
});
