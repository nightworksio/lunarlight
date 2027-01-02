import { inspect } from 'node:util';

import { codes } from '@nightworksio/lunarlight-problem';
import { describe, expect, test } from 'vitest';

import {
    Api,
    Change,
    Committed,
    ENTRY_KINDS,
    File,
    ForgeError,
    type HttpRequest,
    type HttpResponse,
    type Kind,
    Limits,
    Revision,
    type Step,
} from '../src/index.ts';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { Ladder, movedReference } from '../src/files.ts';
import { entryKindOf } from '../src/tree.ts';
import { kindOf, refused } from './thrown.ts';

const SHA = '0123456789abcdef0123456789abcdef01234567';

/** The request `step` sends. */
function sent(step: Step<unknown>): HttpRequest {
    if (step.act !== 'send') {
        throw new TypeError('the flow sends no request');
    }
    return step.request;
}

/** A response of `status` and `body`. */
function response(status: number, body: string | Uint8Array | null): HttpResponse {
    return { status, headers: [], body };
}

const READ =
    'query($owner: String!, $name: String!, $ref: String!) { ' +
    'repository(owner: $owner, name: $name) { id ref(qualifiedName: $ref) { target { oid } } } }';
const MOVE =
    'mutation($input: UpdateRefsInput!) { updateRefs(input: $input) { clientMutationId } }';

/** The answer to the read of the repository's node id, its branch at `oid`. */
function standingAt(oid: string): string {
    return `{"data":{"repository":{"id":"R1","ref":{"target":{"oid":"${oid}"}}}}}`;
}

/** The answer that says the branch was moved, and the one that refuses to move it. */
const MOVED = '{"data":{"updateRefs":{"clientMutationId":null}}}';
const REFUSED = '{"data":{"updateRefs":null},"errors":[{"message":"no such move"}]}';

describe('files on a branch', () => {
    test('a change and a file show no content', () => {
        const change = Change.new('m')
            .create('a', 'hunter2')
            .update('b', new Uint8Array([1, 2]), new Revision('r1'))
            .delete('c', new Revision('r2'));
        expect([change.message(), change.len(), change.isEmpty()]).toEqual(['m', 3, false]);
        expect(Change.new('m').isEmpty()).toBe(true);
        expect(change.toJSON()).toEqual({
            message: 'm',
            files: ['create a, 7 bytes', 'update b, 2 bytes, at r1', 'delete c, at r2'],
        });
        expect(inspect(change)).not.toContain('hunter2');
        const file = new File('a/b', 's', new Revision('r'), new TextEncoder().encode('hunter2'));
        expect(JSON.stringify(file)).toBe(
            '{"path":"a/b","sha":"s","revision":"r","content":"7 bytes"}',
        );
        expect(inspect(file)).not.toContain('hunter2');
        // What a caller changes in the bytes it handed over or was handed is neither's.
        file.content().fill(0);
        expect(new TextDecoder().decode(file.content())).toBe('hunter2');
        const handed = new Uint8Array([1, 2]);
        const changing = Change.new('m').create('a', handed);
        handed.fill(9);
        expect(changing.files()[0]?.content).toEqual(new Uint8Array([1, 2]));
        const sent = Api.github()
            .repository('a/b')
            .commitFiles('main', Change.new('m').create('a', 'hunter2'))
            .start();
        expect(inspect(sent)).not.toContain('aHVudGVyMg');
        expect(JSON.stringify(sent)).not.toContain('aHVudGVyMg');
        expect(exposedBody(sent)).toContain('aHVudGVyMg');
    });

    test('a file is read and a change committed with any client', async () => {
        const read = await Api.gitlab()
            .repository('a/b')
            .file('main', 'a/b')
            .run(() =>
                Promise.resolve(
                    response(
                        200,
                        '{"blob_id":"b","last_commit_id":"c","size":1,"encoding":"base64","content":"eA=="}',
                    ),
                ),
            );
        expect([read?.sha(), read?.revision().asStr(), read?.content()]).toEqual([
            'b',
            'c',
            new Uint8Array([120]),
        ]);
        const made = await Api.codeberg()
            .repository('a/b')
            .commitFiles('main', Change.new('m').create('a', 'x'))
            .run(() => Promise.resolve(response(201, '{"commit":{"sha":"c1"}}')));
        expect(made).toBeInstanceOf(Committed);
        expect(made.commit()).toBe('c1');
    });

    test("a GitHub blob's bytes are read as they are, not as text", () => {
        const flow = Api.github().repository('a/b').file('main', 'a');
        flow.start();
        flow.answer(response(200, '{"type":"file","sha":"s","size":2,"content":""}'));
        const step = flow.answer(response(200, new Uint8Array([0xff, 0])));
        expect(step.act === 'done' ? step.found?.content() : undefined).toEqual(
            new Uint8Array([0xff, 0]),
        );
        // Started again, it reads the same file, at the same path.
        flow.start();
        flow.answer(response(200, '{"type":"file","sha":"s","size":2,"content":""}'));
        const again = flow.answer(response(200, new Uint8Array([0xff, 0])));
        expect(again.act === 'done' ? again.found?.path() : undefined).toBe('a');
    });

    test('GitHub compares each file at the head by its type and sha', () => {
        const change = Change.new('m')
            .update('a', 'x', new Revision('s1'))
            .update('b', 'y', new Revision('s2'));
        const branch = '{"commit":{"sha":"h","commit":{"tree":{"sha":"t"}}}}';
        for (const [second, kind] of [
            ['{"type":"file","sha":"s2"}', undefined],
            ['{"type":"dir","sha":"other","type":"file","sha":"s2"}', undefined],
            ['{"type":"file","sha":"s2","sha":"other"}', 'conflict'],
            ['{"type":"file","sha":"s2","type":"dir"}', 'conflict'],
            ['[{"type":"file","sha":"s2"}]', 'conflict'],
            ['{"type":"file","sha":"other"}', 'conflict'],
            ['{"type":"dir","sha":"s2"}', 'conflict'],
            ['{"type":1,"sha":"s2"}', 'conflict'],
            ['{"type":"file"}', 'conflict'],
            ['"file"', 'conflict'],
            ['not json', 'malformed'],
        ] as const) {
            const flow = Api.github().repository('a/b').commitFiles('main', change);
            flow.start();
            flow.answer(response(200, branch));
            flow.answer(response(201, '{"sha":"b1"}'));
            flow.answer(response(200, '{"type":"file","sha":"s1"}'));
            expect(kindOf(() => flow.answer(response(200, second)))).toBe(kind);
        }
    });

    test("GitHub's blob is written sealed, and its tree in the open", () => {
        const change = Change.new('m').create('a', 'hunter2').create('b', 'y');
        const flow = Api.github().repository('a/b').commitFiles('main', change);
        flow.start();
        const head = '{"commit":{"sha":"h","commit":{"tree":{"sha":"t"}}}}';
        const blob = sent(flow.answer(response(200, head)));
        expect(blob.url.expose()).toBe('https://api.github.com/repos/a/b/git/blobs');
        expect(JSON.stringify(blob)).not.toContain('aHVudGVyMg');
        expect(exposedBody(blob)).toContain('aHVudGVyMg');
        flow.answer(response(201, '{"sha":"b1"}'));
        flow.answer(response(404, null));
        flow.answer(response(404, null));
        const tree = sent(flow.answer(response(201, '{"sha":"b2"}')));
        expect(tree.body).toBe(
            '{"base_tree":"t","tree":[{"mode":"100644","path":"a","sha":"b1","type":"blob"},{"mode":"100644","path":"b","sha":"b2","type":"blob"}]}',
        );
    });

    test("GitHub's ladder makes a blob of each file with content alone, on a head or on nothing", () => {
        const repository = Api.github().repository('a/b');
        const change = Change.new('m').delete('x', new Revision('r')).create('y', '1');
        const asked = (head?: { commit: string; tree: string }): string[] => {
            const ladder = new Ladder(repository, 'b/c', change, head);
            const requests = [ladder.first()];
            for (const sha of ['b1', 't1', 'c1']) {
                requests.push(sent(ladder.answer(response(201, `{"sha":"${sha}"}`))));
            }
            if (head !== undefined) {
                requests.push(sent(ladder.answer(response(200, standingAt('h9')))));
            }
            const done = ladder.answer(response(200, MOVED));
            expect(done.act === 'done' && done.found.commit()).toBe('c1');
            return requests.map(
                (request) =>
                    `${request.method} ${request.url.expose()} ${exposedBody(request) as string}`,
            );
        };
        const at = 'https://api.github.com/repos/a/b/git';
        const tree =
            '[{"mode":"100644","path":"x","sha":null,"type":"blob"},{"mode":"100644","path":"y","sha":"b1","type":"blob"}]';
        expect(asked()).toEqual([
            `POST ${at}/blobs {"content":"MQ==","encoding":"base64"}`,
            `POST ${at}/trees {"tree":${tree}}`,
            `POST ${at}/commits {"message":"m","parents":[],"tree":"t1"}`,
            `POST ${at}/refs {"ref":"refs/heads/b/c","sha":"c1"}`,
        ]);
        expect(asked({ commit: 'h', tree: 't' }).slice(1)).toEqual([
            `POST ${at}/trees {"base_tree":"t","tree":${tree}}`,
            `POST ${at}/commits {"message":"m","parents":["h"],"tree":"t1"}`,
            `POST https://api.github.com/graphql ${JSON.stringify({
                query: READ,
                variables: { name: 'b', owner: 'a', ref: 'refs/heads/b/c' },
            })}`,
            `POST https://api.github.com/graphql ${JSON.stringify({
                query: MOVE,
                variables: {
                    input: {
                        refUpdates: [
                            {
                                afterOid: 'c1',
                                beforeOid: 'h',
                                force: false,
                                name: 'refs/heads/b/c',
                            },
                        ],
                        repositoryId: 'R1',
                    },
                },
            })}`,
        ]);
        const forced = movedReference(repository, 'b/c', 'c2', true);
        expect(exposedBody(forced)).toBe('{"force":true,"sha":"c2"}');
    });

    test("GitHub's file past the bytes an answer is read within is too long, and one within is read by its blob", () => {
        const read = (size: number) => {
            const flow = Api.github()
                .limits(new Limits().answer(10))
                .repository('a/b')
                .file('main', 'a');
            flow.start();
            return flow.answer(
                response(200, `{"type":"file","sha":"s","size":${String(size)},"content":""}`),
            );
        };
        const tooLong = refused(() => read(11));
        expect([tooLong.kind, tooLong.mostBytes]).toEqual(['too_long', 10]);
        expect(
            sent(read(10))
                .headers.find(([name]) => name === 'Accept')?.[1]
                .expose(),
        ).toBe('application/vnd.github.raw+json');
    });

    test('a write the forge refuses as a conflict says its status and what the forge said', () => {
        const flow = Api.github()
            .repository('a/b')
            .commitFiles('main', Change.new('m').create('a', 'x'));
        flow.start();
        try {
            flow.answer(response(409, '{"message":"a is there"}'));
            expect.unreachable();
        } catch (error) {
            expect(error).toMatchObject({ kind: 'conflict', status: 409, answered: 'a is there' });
        }
    });

    test('each kind of entry is told by its type and mode', () => {
        expect(
            [
                ['blob', '100644'],
                ['blob', '100755'],
                ['blob', '120000'],
                ['tree', '040000'],
                ['commit', '160000'],
                ['tag', '100644'],
            ].map(([kind = '', mode = '']) => entryKindOf(kind, mode)),
        ).toEqual(['file', 'executable', 'link', 'directory', 'submodule', undefined]);
        expect(ENTRY_KINDS).toEqual(['file', 'executable', 'link', 'directory', 'submodule']);
    });

    test('a branch is made from a full sha alone', () => {
        const github = Api.github().repository('a/b');
        for (const from of [
            '',
            'abc',
            SHA.toUpperCase(),
            `${SHA}a`,
            `g${SHA.slice(1)}`,
            `${SHA}\n`,
        ]) {
            expect(kindOf(() => github.createBranch('b', from))).toBe('bad_name');
        }
        expect(github.createBranch('b', 'a'.repeat(64)).start().body).toBe(
            `{"ref":"refs/heads/b","sha":"${'a'.repeat(64)}"}`,
        );
        expect(Api.gitlab().repository('a/b').createBranch('b', SHA).start().body).toBe('{}');
    });

    test('a branch is made with a name git gives a branch alone', () => {
        const github = Api.github().repository('a/b');
        for (const name of ['state', 'feature/x', 'a+b/c', 'v1.2', 'x@y', 'a-', 'a.lockx', 'Zoë']) {
            expect(github.createBranch(name, SHA).start().body).toContain(`refs/heads/${name}`);
        }
        for (const name of [
            'state.lock',
            'a.lock/b',
            'a..b',
            'x~1',
            'x^',
            'a:b',
            'a b',
            'a?',
            'a*',
            'a[b',
            'a\\b',
            'a\tb',
            'a\u007fb',
            'a@{b',
            '@',
            'HEAD',
            '-x',
            'a.',
            '.a',
            'a/.b',
            '/a',
            'a/',
            'a//b',
            // Longer than a name is read.
            'a'.repeat(1025),
        ]) {
            expect(
                kindOf(() => github.createBranch(name, SHA)),
                name,
            ).toBe('bad_name');
        }
        // A branch is read by any name, as one made elsewhere may be named so.
        expect(github.branch('state.lock').start().url.expose()).toContain('state.lock');
    });

    test('a branch is removed on every forge, and moved on GitHub alone', () => {
        const github = Api.github().repository('a/b');
        const at = 'https://api.github.com/repos/a/b/git/refs/heads/feature/x';
        const removed = github.deleteBranch('feature/x').start();
        expect([removed.method, removed.url.expose(), removed.body]).toEqual([
            'DELETE',
            at,
            undefined,
        ]);
        const moved = github.moveBranch('feature/x', SHA, true).start();
        expect([moved.method, moved.url.expose(), moved.body]).toEqual([
            'PATCH',
            at,
            `{"force":true,"sha":"${SHA}"}`,
        ]);
        for (const name of ['a/../b', '.a', 'a//b']) {
            expect(
                kindOf(() => github.deleteBranch(name)),
                name,
            ).toBe('bad_name');
            expect(
                kindOf(() => github.moveBranch(name, SHA, false)),
                name,
            ).toBe('bad_name');
        }
        expect(kindOf(() => github.moveBranch('b', '0123456', false))).toBe('bad_name');
        const behind = github.moveBranch('b', SHA, false);
        behind.start();
        const said = '{"message":"Update is not a fast forward"}';
        expect(kindOf(() => behind.answer(response(422, said)))).toBe('conflict');
        for (const api of [Api.gitlab(), Api.codeberg()]) {
            const repository = api.repository('a/b');
            expect(kindOf(() => repository.moveBranch('b', SHA, true))).toBe('unsupported');
            const url = repository.deleteBranch('feature/x').start().url.expose();
            expect(url.endsWith('/branches/feature%2Fx'), url).toBe(true);
        }
    });

    test('a write says what to do about it', () => {
        const { FORGE: code } = codes('https://acme.example/errors', {
            FORGE: { code: 'ACME-8', status: 502, title: 'Forge', docs: 'Look.' },
        });
        const todo = (kind: Kind): string => new ForgeError(kind).explain(code).todo;
        expect(todo('bad_path')).toBe(
            "Name the API by its HTTPS URL, the repository as `owner/name` or a GitLab project's full path, give each title, branch, tag, message and app's issuer, and each file by its path, once.",
        );
        expect(todo('conflict')).toBe(
            'Read what the branch holds now, then write again against it.',
        );
        expect(todo('not_a_file')).toBe('Name the path of a file.');
        expect(todo('missing')).toBe(
            'Make the branch, or name what is there, and read a listing again from its first page.',
        );
        expect(todo('declined')).toBe(
            'Read what the forge said of it, put that right, then ask again.',
        );
    });
});

describe('a change committed from the head a caller names', () => {
    const several = Change.new('m').create('a', 'x').create('b', 'y');
    const api = 'https://api.github.com/repos/a/b';

    test("reads the commit named for its tree, never the branch, on GitHub's several files", () => {
        const flow = Api.github().repository('a/b').commitFilesFrom('main', several, 'h 1');
        expect(flow.start().url.expose()).toBe(`${api}/git/commits/h%201`);
        // Started again, it reads the commit named again.
        expect(flow.start().url.expose()).toBe(`${api}/git/commits/h%201`);
        const blob = sent(flow.answer(response(200, '{"sha":"h 1","tree":{"sha":"t1"}}')));
        expect(blob.url.expose()).toBe(`${api}/git/blobs`);
        const compared = sent(flow.answer(response(201, '{"sha":"b1"}')));
        expect(compared.url.expose()).toBe(`${api}/contents/a?ref=h%201`);
        sent(flow.answer(response(404, null)));
        sent(flow.answer(response(404, null)));
        const tree = sent(flow.answer(response(201, '{"sha":"b2"}')));
        expect(JSON.parse(exposedBody(tree) as string)).toMatchObject({ base_tree: 't1' });
        const commit = sent(flow.answer(response(201, '{"sha":"t2"}')));
        expect(JSON.parse(exposedBody(commit) as string)).toMatchObject({ parents: ['h 1'] });
        sent(flow.answer(response(201, '{"sha":"c2"}')));
        const moved = sent(flow.answer(response(200, standingAt('h9'))));
        expect(JSON.parse(exposedBody(moved) as string)).toMatchObject({
            variables: { input: { refUpdates: [{ beforeOid: 'h 1', afterOid: 'c2' }] } },
        });
        const done = flow.answer(response(200, MOVED));
        expect(done.act === 'done' && done.found.commit()).toBe('c2');
    });

    test('is refused to a token that may not write before a file is compared', () => {
        const change = Change.new('m').delete('x', new Revision('r')).create('y', '1');
        const flow = Api.github().repository('a/b').commitFiles('main', change);
        flow.start();
        const branch = '{"commit":{"sha":"h","commit":{"tree":{"sha":"t"}}}}';
        const blob = sent(flow.answer(response(200, branch)));
        expect(exposedBody(blob)).toBe('{"content":"MQ==","encoding":"base64"}');
        expect(kindOf(() => flow.answer(response(403, null)))).toBe('forbidden');
    });

    test('is refused where the head is not there, holds no tree, or the branch moved on', () => {
        const named = () => {
            const flow = Api.github().repository('a/b').commitFilesFrom('main', several, 'h1');
            flow.start();
            return flow;
        };
        expect(kindOf(() => named().answer(response(404, '{"message":"Not Found"}')))).toBe(
            'missing',
        );
        expect(kindOf(() => named().answer(response(200, '{"sha":"h1"}')))).toBe('malformed');
        const flow = named();
        flow.answer(response(200, '{"sha":"h1","tree":{"sha":"t1"}}'));
        flow.answer(response(201, '{"sha":"b1"}'));
        flow.answer(response(404, null));
        flow.answer(response(404, null));
        for (const sha of ['b2', 't2', 'c2']) {
            flow.answer(response(201, `{"sha":"${sha}"}`));
        }
        flow.answer(response(200, standingAt('h1')));
        flow.answer(response(200, REFUSED));
        expect(kindOf(() => flow.answer(response(200, standingAt('h9'))))).toBe('conflict');
    });

    test('is written as any change where the forge compares in the commit itself', () => {
        const one = Change.new('m').create('a', 'x');
        const first = (flow: { start(): HttpRequest }) => {
            const request = flow.start();
            return [request.method, request.url.expose(), exposedBody(request)];
        };
        const github = Api.github().repository('a/b');
        expect(first(github.commitFilesFrom('main', one, 'h1'))).toEqual(
            first(github.commitFiles('main', one)),
        );
        for (const other of [Api.gitlab(), Api.codeberg()]) {
            const repository = other.repository('a/b');
            for (const change of [one, several]) {
                expect(first(repository.commitFilesFrom('main', change, 'h1'))).toEqual(
                    first(repository.commitFiles('main', change)),
                );
            }
        }
        expect(first(github.commitFilesFrom('main', several, 'h1'))).not.toEqual(
            first(github.commitFiles('main', several)),
        );
    });

    test('names a head a forge is asked for, and a change that writes a file', () => {
        const github = Api.github().repository('a/b');
        for (const head of ['', '.', '..']) {
            expect(kindOf(() => github.commitFilesFrom('main', several, head))).toBe('bad_name');
        }
        expect(kindOf(() => github.commitFilesFrom('main', Change.new('m'), 'h1'))).toBe('empty');
        expect(kindOf(() => github.commitFilesFrom('main', Change.new('m'), ''))).toBe('bad_name');
    });
});

describe("GitHub's branch moved to a commit of several files", () => {
    const change = Change.new('m').delete('a', new Revision('r')).delete('b', new Revision('r'));
    const GRAPHQL = 'POST https://api.github.com/graphql';
    const REST = 'PATCH https://api.github.com/repos/a/b/git/refs/heads/main';

    /**
     * What a commit `c1` made on the head `h1` comes to where the requests after it are answered
     * `answers`: those requests, and what the flow found or failed with.
     */
    function moved(...answers: HttpResponse[]): {
        asked: string[];
        commit?: string | undefined;
        failed?: unknown;
    } {
        const ladder = new Ladder(Api.github().repository('a/b'), 'main', change, {
            commit: 'h1',
            tree: 't',
        });
        ladder.first();
        ladder.answer(response(201, '{"sha":"t1"}'));
        const asked = [sent(ladder.answer(response(201, '{"sha":"c1"}')))];
        const named = (): string[] => asked.map(({ method, url }) => `${method} ${url.expose()}`);
        for (const answer of answers) {
            let step: Step<Committed>;
            try {
                step = ladder.answer(answer);
            } catch (failed) {
                return { asked: named(), failed };
            }
            if (step.act === 'done') {
                return { asked: named(), commit: step.found.commit() };
            }
            asked.push(step.request);
        }
        return { asked: named() };
    }

    test.each([
        [401, '{"message":"Bad credentials"}'],
        [403, '{"message":"Resource not accessible by integration"}'],
        [404, '{"message":"Not Found"}'],
        [200, '{"errors":[{"type":"FORBIDDEN","message":"no"}]}'],
        [200, '{"data":{"repository":null},"errors":[{"type":"NOT_FOUND","path":["repository"]}]}'],
        [200, '<html>'],
    ])('is moved through REST where GraphQL answers %i %s', (status, body) => {
        const read = response(status, body);
        expect(moved(read, response(200, '{}'))).toEqual({ asked: [GRAPHQL, REST], commit: 'c1' });
        const { failed } = moved(read, response(422, '{"message":"Update is not a fast forward"}'));
        expect(failed).toMatchObject({
            kind: 'conflict',
            answered: 'Update is not a fast forward',
        });
    });

    test.each([
        [502, '{"message":"Bad Gateway"}', 'answered'],
        [429, '', 'rate_limited'],
        [200, '{"errors":[{"type":"RATE_LIMITED"}]}', 'rate_limited'],
    ])('is not moved where GraphQL answers %i %s and may answer later', (status, body, kind) => {
        const { asked, failed } = moved(response(status, body));
        expect(asked).toEqual([GRAPHQL]);
        expect(failed).toMatchObject({ kind });
    });

    const failing = response(502, '{"message":"Bad Gateway"}');
    const refusing = response(200, REFUSED);
    test.each([
        [failing, response(200, standingAt('h1')), 'answered', 'Bad Gateway'],
        [failing, response(200, standingAt('h9')), 'conflict', undefined],
        [
            failing,
            response(200, '{"data":{"repository":{"id":"R1","ref":null}}}'),
            'missing',
            undefined,
        ],
        [failing, response(503, ''), 'answered', 'Bad Gateway'],
        // A move refused is one the branch did not hold still for, though GitHub may read it as it
        // was before another's write.
        [refusing, response(200, standingAt('h1')), 'conflict', 'no such move'],
        [refusing, response(503, ''), 'conflict', 'no such move'],
    ])('is settled by where it is where that is not said (%#)', (move, read, kind, said) => {
        const { asked, failed } = moved(response(200, standingAt('h1')), move, read);
        expect(asked).toEqual([GRAPHQL, GRAPHQL, GRAPHQL]);
        expect(failed).toMatchObject({ kind, answered: said });
        // The status is the first answer's where its error stands, and none where the read tells.
        expect((failed as ForgeError).status).toBe(said === undefined ? undefined : move.status);
    });

    test('is at the commit where a read finds it there', () => {
        for (const move of [failing, refusing]) {
            const { commit } = moved(
                response(200, standingAt('h1')),
                move,
                response(200, standingAt('c1')),
            );
            expect(commit).toBe('c1');
        }
    });
});
