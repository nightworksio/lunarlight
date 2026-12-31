// Who a commit names, as the Rust crate names them: these hold each rule here, where the shared
// vectors hold the two to one answer.
import { describe, expect, test } from 'vitest';

import { type HttpRequest, exposedBody } from '@nightworksio/lunarlight-http';

import { checkedSigned, signedOnto, unnamed } from '../src/author.ts';
import { Ladder } from '../src/files.ts';
import { Api, Author, Change, MOST_NAME } from '../src/index.ts';
import { kindOf } from './thrown.ts';

const ada = (): Author => Author.new('Ada', 'ada@example.com');
const bot = Author.new('Bot', 'bot@example.com');

/** The body `request` sends, as JSON. */
function sent(request: HttpRequest): Record<string, unknown> {
    return JSON.parse(exposedBody(request) as string) as Record<string, unknown>;
}

describe('whom a commit names', () => {
    test('each forge is told as it takes them', () => {
        const both = { author: ada(), committer: bot };
        for (const forge of ['github', 'forgejo'] as const) {
            expect(signedOnto(both, forge, { message: 'm' })).toEqual({
                message: 'm',
                author: { name: 'Ada', email: 'ada@example.com' },
                committer: { name: 'Bot', email: 'bot@example.com' },
            });
        }
        expect(signedOnto({ author: ada() }, 'gitlab', { branch: 'b' })).toEqual({
            branch: 'b',
            author_name: 'Ada',
            author_email: 'ada@example.com',
        });
        expect(signedOnto({ committer: bot }, 'gitlab', { branch: 'b' })).toEqual({ branch: 'b' });
        expect(signedOnto({}, 'github', {})).toEqual({});
        expect(signedOnto({ committer: bot }, 'github', {})).toEqual({
            committer: { name: 'Bot', email: 'bot@example.com' },
        });
    });

    test('is refused where a forge or git cannot take it', () => {
        expect(() => {
            checkedSigned({ author: ada() }, 'gitlab');
        }).not.toThrow();
        expect(() => {
            checkedSigned({ committer: ada() }, 'github');
        }).not.toThrow();
        expect(
            kindOf(() => {
                checkedSigned({ committer: ada() }, 'gitlab');
            }),
        ).toBe('unsupported');
        expect(
            kindOf(() => {
                unnamed({ committer: ada() });
            }),
        ).toBe('unsupported');
        expect(
            kindOf(() => {
                unnamed({ author: ada() });
            }),
        ).toBe('unsupported');
        expect(() => {
            unnamed({});
        }).not.toThrow();
        for (const [name, email, refused] of [
            [' ', 'a@example.com', 'empty'],
            ['Ada', '', 'empty'],
            ['Ada <a@example.com>', 'a@example.com', 'bad_name'],
            ['Ada', 'a@example.com>', 'bad_name'],
            ['Ada\nB', 'a@example.com', 'bad_name'],
            ['Ada\rB', 'a@example.com', 'bad_name'],
            ['Ada', 'a\0@example.com', 'bad_name'],
        ] as const) {
            const checked = (): void => {
                checkedSigned({ author: Author.new(name, email) }, 'github');
            };
            expect(kindOf(checked), `${name} ${email}`).toBe(refused);
        }
        const long = Author.new('a'.repeat(MOST_NAME + 1), 'a@example.com');
        expect(
            kindOf(() => {
                checkedSigned({ committer: long }, 'github');
            }),
        ).toBe('bad_name');
        const most = Author.new('a'.repeat(MOST_NAME), 'a@example.com');
        expect(() => {
            checkedSigned({ committer: most }, 'github');
        }).not.toThrow();
        expect([ada().name(), ada().email()]).toEqual(['Ada', 'ada@example.com']);
    });

    test('is named in the commit each forge makes of a change', () => {
        const named = { name: 'Ada', email: 'ada@example.com' };
        const change = Change.new('m').create('a', '1').by(ada()).committedBy(ada());
        expect([change.author()?.name(), change.committer()?.email()]).toEqual([
            'Ada',
            'ada@example.com',
        ]);
        expect(change.create('b', '2').author()?.name()).toBe('Ada');
        for (const api of [Api.github(), Api.codeberg()]) {
            const body = sent(api.repository('a/b').commitFiles('main', change).start());
            expect([body['author'], body['committer']]).toEqual([named, named]);
        }
        const two = change.create('b', '2');
        const forgejo = sent(Api.codeberg().repository('a/b').commitFiles('main', two).start());
        expect(forgejo['author']).toEqual(named);
        const gitlab = Api.gitlab().repository('a/b');
        const authored = Change.new('m').create('a', '1').by(ada());
        const body = sent(gitlab.commitFiles('main', authored).start());
        expect([body['author_name'], body['author_email'], body['committer']]).toEqual([
            'Ada',
            'ada@example.com',
            undefined,
        ]);
        expect(kindOf(() => gitlab.commitFiles('main', change))).toBe('unsupported');
        const blank = Change.new('m').create('a', '1').by(Author.new('', 'a@example.com'));
        expect(kindOf(() => Api.github().repository('a/b').commitFiles('main', blank))).toBe(
            'empty',
        );
        expect(Change.new('m').author()).toBeUndefined();
    });

    test("is named in the commit GitHub's Git data API makes", () => {
        const change = Change.new('m').create('a', '1').create('b', '2').by(ada());
        const ladder = new Ladder(Api.github().repository('a/b'), 'main', change, undefined);
        expect(ladder.first().url.expose()).toMatch(/\/git\/blobs$/u);
        const made = (sha: string): HttpRequest => {
            const step = ladder.answer({ status: 201, headers: [], body: `{"sha":"${sha}"}` });
            if (step.act !== 'send') {
                throw new Error('the ladder goes on');
            }
            return step.request;
        };
        made('b1');
        expect(made('b2').url.expose()).toMatch(/\/git\/trees$/u);
        const commit = made('t1');
        expect(commit.url.expose()).toMatch(/\/git\/commits$/u);
        expect(sent(commit)).toEqual({
            message: 'm',
            tree: 't1',
            parents: [],
            author: { name: 'Ada', email: 'ada@example.com' },
        });
    });
});
