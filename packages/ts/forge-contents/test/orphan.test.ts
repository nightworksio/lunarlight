import { inspect } from 'node:util';

import {
    Api,
    Author,
    Change,
    Committed,
    type HttpResponse,
    type Repository,
    Revision,
} from '@nightworksio/lunarlight-forge';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { describe, expect, test } from 'vitest';

import { kindOf } from '../../forge/test/thrown.ts';
import { driven } from '../../tools/flows.ts';
import { Ensured, createOrphanBranch, ensureOrphanBranch } from '../src/index.ts';

/** The repository `a/b` of `api`. */
function ab(api: Api): Repository {
    return api.repository('a/b');
}

/** A response of `status` and `body`. */
function response(status: number, body: string): HttpResponse {
    return { status, headers: [], body };
}

const TWO = Change.new('Start').create('a', '1').create('dir/b', '2');

describe('a branch made with no history', () => {
    test('is made with any client', async () => {
        const answers = [
            '{"sha":"b1"}',
            '{"sha":"b2"}',
            '{"sha":"t1"}',
            '{"sha":"c1"}',
            '{"ref":"refs/heads/state","object":{"sha":"c1"}}',
        ];
        const asked: string[] = [];
        const made = await createOrphanBranch(ab(Api.github()), 'state', TWO).run((request) => {
            asked.push(request.url.expose());
            return Promise.resolve(response(201, answers[asked.length - 1] ?? ''));
        });
        expect(made).toBeInstanceOf(Committed);
        expect(made.commit()).toBe('c1');
        expect(asked.at(-1)).toBe('https://api.github.com/repos/a/b/git/refs');
    });

    test('asks again from its first request where it is started again', () => {
        const flow = createOrphanBranch(ab(Api.github()), 'state', TWO);
        flow.start();
        flow.answer(response(201, '{"sha":"b0"}'));
        expect(exposedBody(flow.start())).toContain('MQ==');
        flow.answer(response(201, '{"sha":"b1"}'));
        const tree = flow.answer(response(201, '{"sha":"b2"}'));
        expect(tree.act === 'send' ? exposedBody(tree.request) : undefined).toBe(
            '{"tree":[{"mode":"100644","path":"a","sha":"b1","type":"blob"},' +
                '{"mode":"100644","path":"dir/b","sha":"b2","type":"blob"}]}',
        );
        const lab = createOrphanBranch(ab(Api.gitlab()), 'state', TWO);
        const read = lab.start();
        expect(lab.answer(response(200, '{"empty_repo":true}')).act).toBe('send');
        expect(lab.start().url.expose()).toBe(read.url.expose());
    });

    test("shows no file's content", () => {
        const change = Change.new('m').create('a', 'hunter2');
        const first = createOrphanBranch(ab(Api.github()), 'state', change).start();
        expect(inspect(first)).not.toContain('aHVudGVyMg');
        expect(exposedBody(first)).toContain('aHVudGVyMg');
    });

    test('is refused where the repository is not read as one', () => {
        for (const [api, body] of [
            [Api.gitlab(), '{"empty_repo":null}'],
            [Api.codeberg(), '{"empty":"yes"}'],
        ] as const) {
            const flow = createOrphanBranch(ab(api), 'state', TWO);
            flow.start();
            expect(kindOf(() => flow.answer(response(200, body)))).toBe('malformed');
            flow.start();
            expect(kindOf(() => flow.answer(response(403, '')))).toBe('forbidden');
        }
    });

    test('takes no change that replaces or removes a file', () => {
        const repository = ab(Api.codeberg());
        const replaced = Change.new('m').update('a', '1', new Revision('r'));
        expect(kindOf(() => createOrphanBranch(repository, 'state', replaced))).toBe('conflict');
        const twice = Change.new('m').create('a', '1').create('a', '2');
        expect(kindOf(() => createOrphanBranch(repository, 'state', twice))).toBe('too_many');
        const bad = Change.new('m').create('a', '1').update('b', '2', new Revision(''));
        expect(kindOf(() => createOrphanBranch(repository, 'state', bad))).toBe('bad_name');
        // GitHub refuses a name git gives no branch as it refuses a branch that is there, so it is
        // refused before.
        const one = Change.new('m').create('a', '1');
        for (const name of ['state.lock', 'a..b', 'x~1', 'a b', 'a//b']) {
            expect(
                kindOf(() => createOrphanBranch(repository, name, one)),
                name,
            ).toBe('bad_name');
        }
        // Whom it names is held as a commit of the files holds it, as the flow is made.
        const blank = one.by(Author.new('', 'a@example.com'));
        expect(kindOf(() => createOrphanBranch(repository, 'state', blank))).toBe('empty');
        const committed = one.committedBy(Author.new('Bot', 'bot@example.com'));
        expect(kindOf(() => createOrphanBranch(ab(Api.gitlab()), 'state', committed))).toBe(
            'unsupported',
        );
    });
});

describe('a branch with no history ensured', () => {
    const HUB = '{"name":"state","commit":{"sha":"c9"},"protected":false}';
    const LAB = '{"name":"state","commit":{"id":"c9"}}';
    const LADDER = ['{"sha":"b1"}', '{"sha":"b2"}', '{"sha":"t1"}', '{"sha":"c1"}'];

    /** The URL of each request `flow` asks for over `answers`, and what it found or threw. */
    const ensured = (flow: ReturnType<typeof ensureOrphanBranch>, answers: HttpResponse[]) => {
        const { sent, came } = driven(flow, answers.values());
        const found = came !== undefined && 'found' in came ? came.found : came?.failed;
        return [sent.map((request) => `${request.method} ${request.url.expose()}`), found] as const;
    };

    test('is read alone where it is there', () => {
        const [sent, found] = ensured(ensureOrphanBranch(ab(Api.github()), 'state', TWO), [
            response(200, HUB),
        ]);
        expect(sent).toEqual(['GET https://api.github.com/repos/a/b/branches/state']);
        expect(found).toBeInstanceOf(Ensured);
        const there = found as Ensured;
        expect([there.name(), there.branch()?.sha(), there.committed()]).toEqual([
            'there',
            'c9',
            undefined,
        ]);
    });

    test('is found with any client', async () => {
        const asked: string[] = [];
        const found = await ensureOrphanBranch(ab(Api.github()), 'state', TWO).run((request) => {
            asked.push(request.url.expose());
            return Promise.resolve(response(200, HUB));
        });
        expect([found.name(), found.branch()?.sha()]).toEqual(['there', 'c9']);
        expect(asked).toEqual(['https://api.github.com/repos/a/b/branches/state']);
    });

    test('is made with no history where it is not', () => {
        const [sent, found] = ensured(ensureOrphanBranch(ab(Api.gitlab()), 'state', TWO), [
            response(404, ''),
            response(200, '{"empty_repo":true}'),
            response(201, '{"id":"c1"}'),
        ]);
        expect(sent).toEqual([
            'GET https://gitlab.com/api/v4/projects/a%2Fb/repository/branches/state',
            'GET https://gitlab.com/api/v4/projects/a%2Fb',
            'POST https://gitlab.com/api/v4/projects/a%2Fb/repository/commits',
        ]);
        const made = found as Ensured;
        expect([made.name(), made.branch(), made.committed()?.commit()]).toEqual([
            'made',
            undefined,
            'c1',
        ]);
    });

    test("is taken where another's make refuses its own and a second read finds it", () => {
        const raced = (last: HttpResponse) =>
            ensured(ensureOrphanBranch(ab(Api.github()), 'state', TWO), [
                response(404, ''),
                ...LADDER.map((body) => response(201, body)),
                response(422, '{"message":"Reference already exists"}'),
                last,
            ]);
        const [sent, found] = raced(response(200, HUB));
        expect(sent).toHaveLength(7);
        expect(sent[6]).toBe('GET https://api.github.com/repos/a/b/branches/state');
        expect((found as Ensured).name()).toBe('there');
        expect(
            kindOf(() => {
                throw raced(response(404, ''))[1];
            }),
        ).toBe('conflict');
        const forgejo = (last: HttpResponse) =>
            ensured(ensureOrphanBranch(ab(Api.codeberg()), 'state', TWO), [
                response(404, ''),
                response(200, '{"empty":false}'),
                last,
            ])[1];
        expect((forgejo(response(200, LAB)) as Ensured).name()).toBe('there');
        expect(
            kindOf(() => {
                throw forgejo(response(404, ''));
            }),
        ).toBe('unsupported');
    });

    test('ends at any other refusal, and refuses what a branch with no history cannot take', () => {
        const lab = (...answers: HttpResponse[]) =>
            ensured(ensureOrphanBranch(ab(Api.gitlab()), 'state', TWO), answers);
        const [sent, refused] = lab(response(404, ''), response(403, ''));
        expect(sent).toHaveLength(2);
        expect(
            kindOf(() => {
                throw refused;
            }),
        ).toBe('forbidden');
        expect(
            kindOf(() => {
                throw lab(response(403, ''))[1];
            }),
        ).toBe('forbidden');
        expect(kindOf(() => ensureOrphanBranch(ab(Api.github()), 'a..b', TWO))).toBe('bad_name');
        const replacing = Change.new('m').update('a', '1', new Revision('r'));
        expect(kindOf(() => ensureOrphanBranch(ab(Api.github()), 'state', replacing))).toBe(
            'conflict',
        );
    });

    test('reads the branch first where it is started again', () => {
        const flow = ensureOrphanBranch(ab(Api.codeberg()), 'state', TWO);
        const read = flow.start().url.expose();
        flow.answer(response(404, ''));
        expect(flow.start().url.expose()).toBe(read);
        const step = flow.answer(response(200, LAB));
        expect(step.act === 'done' && step.found.name()).toBe('there');
    });
});
