// A branch founded of files of any number, and the authors a write of known files names, as the
// Rust crate makes them: these hold each rule here, where the shared vectors hold the two to one
// answer.
import { inspect } from 'node:util';

import { describe, expect, test } from 'vitest';

import {
    Api,
    Author,
    type Committed,
    type HttpRequest,
    type HttpResponse,
    type Step,
} from '@nightworksio/lunarlight-forge';
import { base64 } from '@nightworksio/lunarlight-encoding';
import { exposedBody } from '@nightworksio/lunarlight-http';

import { kindOf } from '../../forge/test/thrown.ts';
import { type Driven, answeredJson, driven } from '../../tools/flows.ts';
import {
    Files,
    MOST_INLINE_TEXT,
    MOST_TREE_ENTRIES,
    MOST_TREE_TEXT,
    commitAt,
    foundBranch,
    replaceTree,
} from '../src/index.ts';

const github = Api.github().repository('a/b');
const ada = (): Author => Author.new('Ada', 'ada@example.com');

/** The URL and the body `request` sends, as JSON. */
function shown(request: HttpRequest): [string, Record<string, unknown>] {
    const body = JSON.parse(exposedBody(request) as string) as Record<string, unknown>;
    return [request.url.expose(), body];
}

/** The request `step` sends. */
function sending(step: Step<unknown>): HttpRequest {
    if (step.act !== 'send') {
        throw new Error('the flow goes on');
    }
    return step.request;
}

/** What GitHub's Git data API answers it made, `sha`. */
const made = (sha: string): HttpResponse => answeredJson({ sha }, 201);

describe('a branch founded of its files', () => {
    test('is made of trees each on the one before, past what one request takes', () => {
        let files = Files.new('Publish');
        for (let at = 0; at <= MOST_TREE_ENTRIES; at += 1) {
            files = files.hold(`p/${String(at)}`, 'x');
        }
        const long = 'y'.repeat(MOST_INLINE_TEXT + 1);
        files = files.hold('long', long);
        const flow = foundBranch(github, 'pages', files);
        const [blob, held] = shown(flow.start());
        expect(blob).toMatch(/\/git\/blobs$/u);
        expect(held['content']).toBe(base64(new TextEncoder().encode(long)));
        const [first, tree] = shown(sending(flow.answer(made('b1'))));
        expect(first).toMatch(/\/git\/trees$/u);
        expect(tree['base_tree']).toBeUndefined();
        expect(tree['tree']).toHaveLength(MOST_TREE_ENTRIES);
        const [second, rest] = shown(sending(flow.answer(made('t1'))));
        expect(second).toMatch(/\/git\/trees$/u);
        expect(rest['base_tree']).toBe('t1');
        expect(rest['tree']).toEqual([
            {
                path: `p/${String(MOST_TREE_ENTRIES)}`,
                mode: '100644',
                type: 'blob',
                content: 'x',
            },
            { path: 'long', mode: '100644', type: 'blob', sha: 'b1' },
        ]);
        const [, commit] = shown(sending(flow.answer(made('t2'))));
        expect(commit).toEqual({ message: 'Publish', tree: 't2', parents: [] });
    });

    test('is cut where its text would pass what one request takes', () => {
        const piece = 'z'.repeat(MOST_INLINE_TEXT);
        let files = Files.new('Publish');
        for (let at = 0; at < 5; at += 1) {
            files = files.hold(`p/${String(at)}`, piece);
        }
        const [, body] = shown(foundBranch(github, 'pages', files).start());
        expect(body['tree']).toHaveLength(Math.ceil(MOST_TREE_TEXT / MOST_INLINE_TEXT));
        const most = Files.new('m').hold('a', 'z'.repeat(MOST_INLINE_TEXT));
        const [url] = shown(foundBranch(github, 'pages', most).start());
        expect(url).toMatch(/\/git\/trees$/u);
        const nul = Files.new('m').hold('a', new Uint8Array([97, 0]));
        expect(shown(foundBranch(github, 'pages', nul).start())[0]).toMatch(/\/git\/blobs$/u);
    });

    test('is cut by no blob, which is no text of its tree', () => {
        // A blob's bytes are no text of the tree's request: beside four pieces that fill it, it
        // goes in the same one.
        let files = Files.new('Publish').hold('long', 'y'.repeat(MOST_INLINE_TEXT + 1));
        for (let at = 0; at < MOST_TREE_TEXT / MOST_INLINE_TEXT; at += 1) {
            files = files.hold(`p/${String(at)}`, 'z'.repeat(MOST_INLINE_TEXT));
        }
        const flow = foundBranch(github, 'pages', files);
        expect(shown(flow.start())[0]).toMatch(/\/git\/blobs$/u);
        const [, tree] = shown(sending(flow.answer(made('b1'))));
        expect(tree['tree']).toHaveLength(MOST_TREE_TEXT / MOST_INLINE_TEXT + 1);
    });

    test('is refused before anything is asked where its files are no commit', () => {
        const kind = (files: Files) => kindOf(() => foundBranch(github, 'pages', files));
        const one = Files.new('m').hold('a', '1');
        expect(kind(Files.new(' ').hold('a', '1'))).toBe('empty');
        expect(kind(one.hold('../b', '1'))).toBe('bad_path');
        expect(kind(one.remove('a'))).toBe('too_many');
    });

    test('is one commit of an empty repository on GitLab and Forgejo', () => {
        let files = Files.new('Publish');
        for (let at = 0; at < 150; at += 1) {
            files = files.hold(`p/${String(at)}`, String(at));
        }
        for (const [api, read, answered, path] of [
            [Api.gitlab(), { id: 1, empty_repo: true }, { id: 'c1' }, '/repository/commits'],
            [Api.codeberg(), { empty: true }, { commit: { sha: 'c1' } }, '/contents'],
        ] as const) {
            const repository = api.repository('a/b');
            const run = (answers: HttpResponse[]): Driven<Committed> =>
                driven(foundBranch(repository, 'pages', files), answers.values());
            const { sent, came } = run([answeredJson(read), answeredJson(answered, 201)]);
            expect(came !== undefined && 'found' in came ? came.found.commit() : undefined).toBe(
                'c1',
            );
            expect(sent.map((request) => request.method)).toEqual(['GET', 'POST']);
            const [, whole] = sent;
            if (whole === undefined) {
                throw new Error('the commit is asked for');
            }
            const [url, body] = shown(whole);
            expect(url.endsWith(path)).toBe(true);
            expect(body['branch']).toBe('pages');
            expect((body['actions'] ?? body['files']) as unknown[]).toHaveLength(150);
            expect(inspect(whole)).not.toContain('p/149');
            const held = {
                ...read,
                ...('empty' in read ? { empty: false } : { empty_repo: false }),
            };
            const refused = run([answeredJson(held)]).came;
            expect(
                kindOf(() => {
                    throw refused !== undefined && 'failed' in refused ? refused.failed : refused;
                }),
            ).toBe('unsupported');
            const missing = run([answeredJson({}, 404)]).came;
            expect(
                kindOf(() => {
                    throw missing !== undefined && 'failed' in missing ? missing.failed : missing;
                }),
            ).toBe('missing');
        }
    });
});

describe('the files of a write from a known head', () => {
    test('name an author and a committer where the write takes one', () => {
        const files = Files.new('m').hold('a', '1').by(ada()).committedBy(ada());
        const head = '0'.repeat(40);
        expect(kindOf(() => commitAt(github, 'main', files, head))).toBe('unsupported');
        expect(
            kindOf(() =>
                commitAt(github, 'main', Files.new('m').hold('a', '1').committedBy(ada()), head),
            ),
        ).toBe('unsupported');
        expect(() => replaceTree(github, 'main', files, head)).not.toThrow();
        const blank = Files.new('m').hold('a', '1').by(Author.new(' ', 'a@example.com'));
        expect(kindOf(() => replaceTree(github, 'main', blank, head))).toBe('empty');
        expect(kindOf(() => foundBranch(github, 'pages', blank))).toBe('empty');
        const gitlab = Api.gitlab().repository('a/b');
        expect(kindOf(() => foundBranch(gitlab, 'pages', files))).toBe('unsupported');
        expect(() =>
            foundBranch(gitlab, 'pages', Files.new('m').hold('a', '1').by(ada())),
        ).not.toThrow();
        expect(Files.new('m').by(ada()).hold('a', '1').remove('b').signed().author?.name()).toBe(
            'Ada',
        );
    });

    test('name whom they name in the commit of a tree replaced', () => {
        const files = Files.new('m').hold('a', '1').by(ada());
        const flow = replaceTree(github, 'main', files, '0'.repeat(40));
        flow.start();
        const read = {
            data: { repository: { id: 'R_1', ref: { target: { oid: '0'.repeat(40) } } } },
        };
        sending(flow.answer(answeredJson(read)));
        const [, commit] = shown(sending(flow.answer(made('t1'))));
        expect(commit['author']).toEqual({ name: 'Ada', email: 'ada@example.com' });
        const founded = foundBranch(github, 'pages', files);
        founded.start();
        const [, first] = shown(sending(founded.answer(made('t1'))));
        expect(first['author']).toEqual({ name: 'Ada', email: 'ada@example.com' });
    });
});
